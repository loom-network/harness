use super::{App, Failure, Result};
use axum::{
    Json,
    body::to_bytes,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Identity {
    pub id: Uuid,
    pub server: String,
    pub history: Option<Uuid>,
    pub inspect: Option<Inspection>,
    pub name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Inspection {
    pub id: Uuid,
    pub previous: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Read {
    ServerList,
    Regions {
        server: String,
    },
    Pages,
    Page {
        addon: String,
        id: String,
    },
    Service {
        service: String,
        version: u16,
        method: String,
        data: Value,
    },
    Addons,
    RoutingTraces,
    RoutingTrace {
        id: Uuid,
    },
    Maintenance {
        server: String,
    },
}

#[derive(Deserialize, serde::Serialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Operation {
    ServerList {
        revision: u64,
        settings: crate::config::server_list::ServerList,
        apply: Option<bool>,
    },
    Settings {
        name: String,
        revision: u64,
        changes: serde_json::Map<String, Value>,
        apply: bool,
    },
    Rollback {
        name: String,
        revision: u64,
    },
    Evacuate {
        server: String,
        target: String,
        limit: usize,
    },
    Drain {
        server: String,
    },
    Reopen {
        server: String,
    },
    RestartManaged {
        server: String,
        boot: Uuid,
    },
    ProxyDrain,
    ProxyReopen,
    Reload,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Reply {
    #[serde(default = "ok")]
    pub status: u16,
    pub body: Value,
    #[serde(default)]
    pub operation: Option<Operation>,
    #[serde(default)]
    pub read: Option<Read>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u32>,
}

fn ok() -> u16 {
    200
}

fn token(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn header_value<'a>(req: &'a Request, name: &str) -> &'a str {
    req.headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

impl App {
    fn cookie(&self) -> String {
        format!("harness_{}_{}", self.owner, self.port)
    }

    async fn parse(&self, request: Request) -> Result<Value> {
        let host = header_value(&request, "host");
        let origin = header_value(&request, "origin");
        let post = request.method() == Method::POST;
        if (!post && request.method() != Method::GET) || request.uri().path().len() > 256 {
            return Err(Failure::Invalid);
        }
        if (post || !origin.is_empty()) && origin != format!("http://{host}") {
            return Err(Failure::Forbidden);
        }
        if post
            && header_value(&request, "content-type").split(';').next() != Some("application/json")
        {
            return Err(Failure::Invalid);
        }
        let cookie = header_value(&request, "cookie")
            .split(';')
            .filter_map(|part| part.trim().split_once('='))
            .find(|(name, value)| *name == self.cookie() && token(value))
            .map(|(_, value)| value.to_owned());
        let path = request.uri().path().trim_start_matches("/api/").to_string();
        let body = if post {
            let bytes = to_bytes(request.into_body(), 4096)
                .await
                .map_err(|_| Failure::Invalid)?;
            serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)?
        } else {
            Value::Null
        };
        let network = self.runtime.snapshot();
        let config = network
            .config
            .web
            .apps
            .get(&self.owner)
            .filter(|app| app.port == self.port && app.network)
            .ok_or(Failure::Forbidden)?;
        Ok(json!({
            "method":if post {"POST"} else {"GET"}, "path":path, "body":body,
            "token":cookie, "authenticated":false, "preview":config.preview
        }))
    }

    fn response(&self, reply: Reply) -> Result<Response> {
        let status = StatusCode::from_u16(reply.status).map_err(|_| Failure::Unavailable)?;
        if !status.is_success() && !status.is_client_error() && !status.is_server_error() {
            return Err(Failure::Unavailable);
        }
        let mut response = (status, Json(reply.body)).into_response();
        if let Some(value) = reply.token {
            let seconds = reply.expires_in.unwrap_or(0);
            if !value.is_empty() && (!token(&value) || !(1..=86400).contains(&seconds)) {
                return Err(Failure::Unavailable);
            }
            let cookie = format!(
                "{}={value}; Path=/api; Max-Age={seconds}; HttpOnly; SameSite=Strict",
                self.cookie()
            );
            response.headers_mut().insert(
                header::SET_COOKIE,
                cookie.parse().map_err(|_| Failure::Unavailable)?,
            );
        }
        Ok(response)
    }
}

pub(super) async fn serve(State(app): State<App>, request: Request) -> Response {
    let result = async {
        let input = app.parse(request).await?;
        let reply = app.dispatch(input).await?;
        app.response(reply)
    }
    .await;
    let mut response = result.unwrap_or_else(IntoResponse::into_response);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    response
}
