mod api;
mod bridge;
mod metrics;
pub(crate) use metrics::sample;
mod actions;
mod reads;
mod settings;

use crate::routing::runtime::Runtime;
use axum::{
    Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Failure>;

enum Failure {
    Forbidden,
    Invalid,
    Conflict,
    NotFound,
    Validation(String),
    Unavailable,
}

impl From<anyhow::Error> for Failure {
    fn from(_: anyhow::Error) -> Self {
        Self::Unavailable
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "Your current game permissions do not allow this.",
            ),
            Self::Invalid => (StatusCode::BAD_REQUEST, "Invalid request."),
            Self::Conflict => (
                StatusCode::CONFLICT,
                "Configuration changed. Refresh and try again.",
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "The requested record is no longer available.",
            ),
            Self::Validation(message) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"message":message})),
                )
                    .into_response();
            }
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The operation could not be completed.",
            ),
        };
        (status, Json(serde_json::json!({"message":message}))).into_response()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone)]
struct App {
    runtime: Runtime,
    owner: String,
    port: u16,
}

pub fn router(runtime: Runtime, owner: &str, port: u16) -> Router {
    let state = App {
        runtime,
        owner: owner.into(),
        port,
    };
    Router::new().fallback(api::serve).with_state(state)
}
