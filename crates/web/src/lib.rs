mod config;
mod files;
mod forward;
mod node;

use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
pub use config::{Config, Declaration};
use config::{Framework, Plan};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use tokio::{
    net::TcpListener,
    sync::{Mutex, watch},
    task::JoinHandle,
};

#[derive(Clone)]
pub struct Web {
    sites: Arc<Mutex<BTreeMap<u16, Site>>>,
    stopping: watch::Sender<bool>,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            sites: Default::default(),
            stopping: watch::channel(false).0,
        }
    }
}

struct Site {
    target: watch::Sender<Option<Arc<Target>>>,
    task: JoinHandle<()>,
}

impl Drop for Site {
    fn drop(&mut self) {
        self.target.send_replace(None);
        self.task.abort();
    }
}

struct Target {
    site: Service,
    api: Option<Router>,
}

enum Service {
    Static(files::Files),
    Server(node::Server),
}

impl Service {
    async fn prepare(plan: &Plan) -> Result<Self> {
        if plan.framework != Framework::Static {
            if plan.development {
                return Ok(Self::Server(node::start(plan).await?));
            }
            node::build(plan).await?;
        }
        if let Some(output) = &plan.output {
            let root = config::inside(&plan.root, output)?;
            let spa = plan.spa;
            let files =
                tokio::task::spawn_blocking(move || files::Files::load(&root, spa)).await??;
            return Ok(Self::Static(files));
        }
        Ok(Self::Server(node::start(plan).await?))
    }
}

#[derive(Clone)]
struct Listener {
    port: u16,
    current: watch::Receiver<Option<Arc<Target>>>,
}

async fn serve(State(listener): State<Listener>, request: Request) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if !host.is_some_and(|host| {
        host == format!("127.0.0.1:{}", listener.port)
            || host.eq_ignore_ascii_case(&format!("localhost:{}", listener.port))
            || (listener.port == 80 && matches!(host, "localhost" | "127.0.0.1"))
    }) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let Some(target) = listener.current.borrow().clone() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if request.uri().path().starts_with("/api/")
        && let Some(api) = &target.api
    {
        use tower::ServiceExt;
        return api
            .clone()
            .oneshot(request)
            .await
            .unwrap_or_else(|never| match never {});
    }
    match &target.site {
        Service::Static(files) => files.serve(request),
        Service::Server(server) => match forward::send(server.port, request).await {
            Ok(response) => response,
            Err(error) => {
                eprintln!("Web request failed: {error}");
                StatusCode::BAD_GATEWAY.into_response()
            }
        },
    }
}

impl Web {
    pub async fn apply<'a>(
        &self,
        config: &Config,
        apps: impl Iterator<Item = (&'a str, &'a Path, &'a Declaration)>,
        api: impl Fn(&str, u16) -> Router,
    ) -> Result<()> {
        let declared: BTreeMap<_, _> = apps.map(|(name, root, web)| (name, (root, web))).collect();
        let mut sites = self.sites.lock().await;
        let mut stopping = self.stopping.subscribe();
        ensure!(!*stopping.borrow(), "Web hosting is shutting down");
        let mut prepared = BTreeMap::new();
        for (name, app) in &config.apps {
            let (root, web) = declared
                .get(name.as_str())
                .with_context(|| format!("Missing web declaration for {name}"))?;
            let plan = web.plan(name, root, app, config.development)?;
            ensure!(
                app.port != 0 && !prepared.contains_key(&app.port),
                "Invalid web port"
            );
            let listener = if sites.contains_key(&app.port) {
                None
            } else {
                Some(
                    TcpListener::bind(("127.0.0.1", app.port))
                        .await
                        .with_context(|| format!("Cannot bind web port for {name}"))?,
                )
            };
            prepared.insert(app.port, (plan, listener));
        }
        // Keep the previous revision reachable until all builds and servers are ready.
        let mut ready = BTreeMap::new();
        for (port, (plan, listener)) in prepared {
            let site = tokio::select! {
                _ = stopping.changed() => anyhow::bail!("Web hosting is shutting down"),
                result = Service::prepare(&plan) => result.with_context(|| format!("Web app {}", plan.name))?,
            };
            let routes = plan.network.then(|| api(&plan.name, port));
            let target = Arc::new(Target { site, api: routes });
            ready.insert(port, (plan, listener, target));
        }
        sites.retain(|port, _| ready.contains_key(port));
        for (port, (plan, listener, target)) in ready {
            let mode = if plan.development {
                "development"
            } else {
                "production"
            };
            eprintln!(
                "Web {} ({mode}) listening on http://127.0.0.1:{port}/",
                plan.name
            );
            if let Some(listener) = listener {
                let (sender, receiver) = watch::channel(Some(target));
                let state = Listener {
                    port,
                    current: receiver,
                };
                let router = Router::new().fallback(serve).with_state(state);
                let task = tokio::spawn(async move {
                    if let Err(error) = axum::serve(listener, router).await {
                        eprintln!("Web listener stopped: {error}");
                    }
                });
                sites.insert(
                    port,
                    Site {
                        target: sender,
                        task,
                    },
                );
            } else if let Some(site) = sites.get_mut(&port) {
                site.target.send_replace(Some(target));
            }
        }
        Ok(())
    }

    pub async fn stop(&self) {
        self.stopping.send_replace(true);
        self.sites.lock().await.clear();
    }
}
