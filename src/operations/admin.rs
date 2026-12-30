use crate::routing::runtime::Runtime;
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::net::SocketAddr;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use uuid::Uuid;

#[derive(Clone)]
struct Admin {
    runtime: Runtime,
    token: Arc<str>,
}

pub(crate) fn token() -> Result<String> {
    let token = std::env::var("HARNESS_ADMIN_TOKEN")
        .context("Set HARNESS_ADMIN_TOKEN for administration")?;
    ensure!(
        (32..=128).contains(&token.len())
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "Expected a 32–128 character admin token"
    );
    Ok(token)
}

impl Admin {
    fn authorize(&self, headers: &HeaderMap) -> Result<(), StatusCode> {
        let value = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .unwrap_or("");
        if bool::from(value.as_bytes().ct_eq(self.token.as_bytes())) {
            Ok(())
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

pub async fn start(address: SocketAddr, runtime: Runtime) -> Result<()> {
    let admin = Admin {
        runtime,
        token: token()?.into(),
    };
    let app = Router::new()
        .route("/metrics", get(metrics))
        .route("/history/{player}", get(history))
        .route("/traces/{trace}", get(trace))
        .route("/reload", post(reload))
        .route("/proxy-drain", post(drain))
        .route("/proxy-reopen", post(reopen))
        .route("/proxy-status", get(proxy_status))
        .with_state(admin);
    let listener = TcpListener::bind(address).await?;
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("Administration stopped: {error}");
        }
    });
    Ok(())
}

async fn proxy_status(
    State(admin): State<Admin>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    admin.authorize(&headers)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(crate::cluster::gateway::Readiness::from_runtime(
            &admin.runtime,
        )),
    ))
}

async fn metrics(State(admin): State<Admin>, headers: HeaderMap) -> Result<Response, StatusCode> {
    admin.authorize(&headers)?;
    let data = crate::operations::metrics::render(&admin.runtime.snapshot());
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        data,
    )
        .into_response())
}

async fn drain(
    State(admin): State<Admin>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    admin.authorize(&headers)?;
    admin
        .runtime
        .draining
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(Json(serde_json::json!({"draining":true})))
}

async fn reopen(
    State(admin): State<Admin>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, StatusCode> {
    admin.authorize(&headers)?;
    admin
        .runtime
        .draining
        .store(false, std::sync::atomic::Ordering::Release);
    Ok(Json(serde_json::json!({"draining":false})))
}

async fn history(
    State(admin): State<Admin>,
    headers: HeaderMap,
    Path(player): Path<Uuid>,
) -> Result<Response, StatusCode> {
    admin.authorize(&headers)?;
    let data = admin.runtime.snapshot().telemetry.history(player);
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(data)).into_response())
}

async fn trace(
    State(admin): State<Admin>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    admin.authorize(&headers)?;
    let record = admin
        .runtime
        .snapshot()
        .telemetry
        .trace(id)
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(record.as_ref().clone()),
    ))
}

async fn reload(State(admin): State<Admin>, headers: HeaderMap) -> Result<Response, StatusCode> {
    admin.authorize(&headers)?;
    match admin.runtime.reload().await {
        Ok(revision) => Ok(Json(serde_json::json!({"revision":revision})).into_response()),
        Err(error) => {
            eprintln!("Reload rejected: {error}");
            Ok((
                StatusCode::BAD_REQUEST,
                "Configuration rejected. Previous revision remains active.",
            )
                .into_response())
        }
    }
}

pub async fn cli(path: &str, action: &str, argument: Option<String>) -> Result<()> {
    let address: SocketAddr = if let Ok(address) = std::env::var("HARNESS_ADMIN_ADDRESS") {
        address.parse()?
    } else {
        crate::config::Config::load(path)?
            .admin_listen
            .context("Missing admin_listen")?
    };
    ensure!(address.ip().is_loopback(), "Administration must be local");
    let endpoint = match action {
        "history" => format!(
            "history/{}",
            argument
                .context("Expected a player UUID")?
                .parse::<Uuid>()?
        ),
        "trace" => format!(
            "traces/{}",
            argument.context("Expected a trace UUID")?.parse::<Uuid>()?
        ),
        _ => action.to_owned(),
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(if action == "reload" {
            390
        } else {
            5
        }))
        .build()?;
    let url = format!("http://{address}/{endpoint}");
    let request = if matches!(action, "reload" | "proxy-drain" | "proxy-reopen") {
        client.post(url)
    } else {
        client.get(url)
    };
    let response = request
        .bearer_auth(token()?)
        .send()
        .await?
        .error_for_status()?;
    println!("{}", response.text().await?);
    Ok(())
}
