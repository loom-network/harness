use super::Node;
use crate::routing::runtime::Runtime;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[derive(Deserialize, Serialize)]
pub(crate) struct Readiness {
    accepting: bool,
    listen: SocketAddr,
    coordinator: Option<SocketAddr>,
    offline_fixture: bool,
    #[serde(default)]
    pub(super) forwarded_address: bool,
}

impl Readiness {
    pub(crate) fn from_runtime(runtime: &Runtime) -> Self {
        let network = runtime.snapshot();
        Self {
            accepting: !runtime.draining.load(Ordering::Acquire),
            listen: network.config.listen,
            coordinator: network.config.cluster.as_ref().map(|config| config.address),
            offline_fixture: network.config.offline_fixture,
            forwarded_address: network
                .config
                .cluster
                .as_ref()
                .is_some_and(|cluster| cluster.gateway.is_some()),
        }
    }
}

pub(super) struct Probe {
    http: reqwest::Client,
    token: String,
    coordinator: SocketAddr,
    loopback: bool,
}

impl Probe {
    pub(super) fn new(coordinator: SocketAddr, gateway: SocketAddr) -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_millis(450))
                .build()?,
            token: crate::operations::admin::token()?,
            coordinator,
            loopback: gateway.ip().is_loopback(),
        })
    }

    pub(super) async fn accepting(&self, node: Node) -> Option<Readiness> {
        let response = self
            .http
            .get(format!("http://{}/proxy-status", node.admin))
            .bearer_auth(&self.token)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .ok()?;
        let readiness = response.json::<Readiness>().await.ok()?;
        (readiness.accepting
            && readiness.listen == node.game
            && readiness.coordinator == Some(self.coordinator)
            && (self.loopback || !readiness.offline_fixture))
            .then_some(readiness)
    }
}
