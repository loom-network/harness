use super::{Config, token};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{OriginalUri, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use harness_coordination::{Authority, Reply, Request};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

#[derive(Clone)]
struct Service {
    authority: Arc<Mutex<Authority>>,
    lease_token: Arc<str>,
    admin_token: Arc<str>,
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
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let reply = tokio::task::spawn_blocking(move || {
        service.authority.lock().unwrap().execute(request, now)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::CONFLICT)?;
    Ok(Json(reply))
}

pub async fn serve(config: &Config) -> Result<()> {
    let lease_token = token("HARNESS_CLUSTER_TOKEN")?;
    let service = Service {
        authority: Arc::new(Mutex::new(Authority::open(&config.state)?)),
        lease_token: format!("Bearer {lease_token}").into(),
        admin_token: format!("Bearer {}", token("HARNESS_ADMIN_TOKEN")?).into(),
    };
    let app = Router::new()
        .route("/lease", post(handle))
        .route("/admin", post(handle))
        .with_state(service);
    let listener = tokio::net::TcpListener::bind(config.address).await?;
    let gateway = if let Some(gateway) = &config.gateway {
        Some(super::gateway::Gateway::bind(gateway, config.address, &lease_token).await?)
    } else {
        None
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
    if let Some(gateway) = gateway {
        tokio::select! {
            result = control => result,
            result = gateway.serve() => result,
        }
    } else {
        control.await
    }
}
