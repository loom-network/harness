use super::{Config, token};
use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{OriginalUri, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use harness_coordination::{Authority, PostgresAuthority, Reply, Request, StorageUnavailable};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

#[derive(Clone)]
struct Service {
    authority: Store,
    lease_token: Arc<str>,
    admin_token: Arc<str>,
}

#[derive(Clone)]
enum Store {
    Disk(Arc<Mutex<Authority>>),
    Postgres(PostgresAuthority),
}

impl Store {
    async fn execute(self, request: Request) -> Result<Reply, StatusCode> {
        let result = match self {
            Self::Disk(authority) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                tokio::task::spawn_blocking(move || authority.lock().unwrap().execute(request, now))
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            }
            Self::Postgres(authority) => authority.execute(request).await,
        };
        result.map_err(|error| {
            if error.is::<StorageUnavailable>() {
                StatusCode::SERVICE_UNAVAILABLE
            } else {
                StatusCode::CONFLICT
            }
        })
    }
}

async fn handle(
    State(service): State<Service>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Json(request): Json<Request>,
) -> Result<Json<Reply>, StatusCode> {
    let admin = matches!(request, Request::Moderate { .. } | Request::List);
    let token = if admin {
        &service.admin_token
    } else {
        &service.lease_token
    };
    let raw = headers
        .get("authorization")
        .map_or(&[][..], |v| v.as_bytes());
    if admin != (uri.path() == "/admin") || !bool::from(raw.ct_eq(token.as_bytes())) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(service.authority.execute(request).await?))
}

pub(super) async fn serve(config: &Config, independent: bool, standby: bool) -> Result<()> {
    let lease_token = token("HARNESS_CLUSTER_TOKEN")?;
    let admin_token = format!("Bearer {}", token("HARNESS_ADMIN_TOKEN")?).into();
    let Some(authority) = store(config, standby).await? else {
        return Ok(());
    };
    let service = Service {
        authority,
        lease_token: format!("Bearer {lease_token}").into(),
        admin_token,
    };
    let app = Router::new()
        .route("/lease", post(handle))
        .route("/admin", post(handle))
        .with_state(service);
    let Some(listener) = super::failover::bind(config.address, standby).await? else {
        return Ok(());
    };
    eprintln!("Coordinator listening on {}", config.address);
    let control = async {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    };
    if !independent && let Some(gateway) = &config.gateway {
        let front = async {
            if let Some(gateway) =
                super::gateway::Gateway::bind(gateway, config.address, &lease_token, standby)
                    .await?
            {
                gateway.serve().await?;
            }
            Ok(())
        };
        tokio::select! {
            result = control => result,
            result = front => result,
        }
    } else {
        control.await
    }
}

async fn store(config: &Config, standby: bool) -> Result<Option<Store>> {
    if let Some(namespace) = &config.postgres_namespace {
        let url = std::env::var("HARNESS_COORDINATOR_DATABASE_URL")
            .context("Set HARNESS_COORDINATOR_DATABASE_URL for PostgreSQL coordination")?;
        return Ok(Some(Store::Postgres(
            PostgresAuthority::connect(&url, namespace).await?,
        )));
    }
    let path = config
        .state
        .as_deref()
        .context("Missing coordinator ledger path")?;
    Ok(authority(path, standby)
        .await?
        .map(|disk| Store::Disk(Arc::new(Mutex::new(disk)))))
}

async fn authority(path: &Path, standby: bool) -> Result<Option<Authority>> {
    if !standby {
        return Authority::open(path).map(Some);
    }
    eprintln!("Coordinator standby waiting for the ledger lock");
    super::failover::wait(|| async {
        Authority::try_open(path).context("Opening coordinator ledger")
    })
    .await
}
