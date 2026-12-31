mod process;
mod record;
mod restart;
mod retirement;

use super::backend::Player;
use super::control::{Health, Network};
use crate::operations::telemetry::Trace;
use anyhow::Result;
use process::Process;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::net::TcpListener;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

type Slots = HashMap<String, Arc<Mutex<Process>>>;

#[derive(Clone, Default)]
pub(super) struct Instances(Arc<std::sync::Mutex<Slots>>);

impl Instances {
    fn slot(&self, id: &str) -> Arc<Mutex<Process>> {
        self.0.lock().unwrap().entry(id.into()).or_default().clone()
    }

    pub(super) async fn observe(&self, network: &Network, id: &str, health: Option<&Health>) {
        let server = &network.config.servers[id];
        let settings = server.on_demand.as_ref().expect("managed server");
        let slot = self.slot(id);
        let Ok(mut process) = slot.try_lock() else {
            return;
        };
        match process.observe(settings, health, || {
            available(server.address, server.control)
        }) {
            Ok(Some(status)) => eprintln!("Managed Loom server {id} exited: {status}"),
            Err(error) => eprintln!("Managed Loom server {id}: {error:#}"),
            Ok(None) => {}
        }
        if let Some(idle) = settings.idle_timeout() {
            retirement::tick(network, &mut process, id, health, idle).await;
        }
    }
}

#[derive(Debug)]
pub(crate) struct Warming;

impl std::fmt::Display for Warming {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Loom instance is warming up")
    }
}

impl std::error::Error for Warming {}

enum Wake {
    Warming,
    Reachable,
    Unavailable,
}

impl Network {
    pub(crate) fn startup_window(&self, target: &str) -> std::time::Duration {
        self.direct_targets(target)
            .iter()
            .filter_map(|id| self.config.servers[id].on_demand.as_ref())
            .map(crate::config::ManagedServer::startup_timeout)
            .max()
            .unwrap_or_default()
    }

    pub(crate) fn can_wake(&self, target: &str, player: Uuid, current: Option<&str>) -> bool {
        self.direct_targets(target)
            .iter()
            .any(|id| self.cold_instance(id, player, current))
    }

    pub(crate) fn can_queue(&self, target: &str, player: Uuid, current: Option<&str>) -> bool {
        self.cluster.is_some()
            && self
                .direct_targets(target)
                .iter()
                .any(|id| self.managed_for(id, player, current))
    }

    fn managed_for(&self, id: &str, player: Uuid, current: Option<&str>) -> bool {
        self.config.servers.get(id).is_some_and(|server| {
            server.on_demand.is_some()
                && current != Some(id)
                && (current.is_none() || !server.reconnect_only)
                && server
                    .permission
                    .as_ref()
                    .is_none_or(|grant| self.can_join(player, id, grant))
        })
    }

    fn cold_instance(&self, id: &str, player: Uuid, current: Option<&str>) -> bool {
        self.managed_for(id, player, current)
            && self
                .sample(id)
                .is_none_or(|(health, _)| !health.ready && !health.draining)
    }

    pub(super) async fn wake(
        &self,
        target: &str,
        player: &Player,
        current: Option<&str>,
        trace: &mut Trace,
    ) -> bool {
        for id in self.direct_targets(target) {
            if !self.cold_instance(id, player.profile.player, current) {
                continue;
            }
            let server = &self.config.servers[id];
            if current.is_some()
                && server
                    .required_channels
                    .iter()
                    .any(|channel| !player.channels.contains(channel))
            {
                continue;
            }
            match self.start_instance(id).await {
                Ok(Wake::Warming) => {
                    trace.stage("instance startup");
                    return true;
                }
                Ok(Wake::Reachable)
                    if !self
                        .candidates(id, player.profile.player, current, false)
                        .is_empty() =>
                {
                    return false;
                }
                Ok(_) => {}
                Err(error) => eprintln!("Cannot start managed Loom server {id}: {error:#}"),
            }
        }
        false
    }

    async fn start_instance(&self, id: &str) -> Result<Wake> {
        let server = &self.config.servers[id];
        let settings = server.on_demand.as_ref().expect("managed server");
        let slot = self.instances.slot(id);
        let mut process = slot.lock().await;
        process.poll(settings)?;
        if let Some(started) = process.launched() {
            return Ok(if started.elapsed() < settings.startup_timeout() {
                Wake::Warming
            } else {
                Wake::Unavailable
            });
        }
        if !process.can_launch() {
            return Ok(Wake::Unavailable);
        }
        let Some(lease) = Process::lease(settings)? else {
            return Ok(Wake::Warming);
        };
        if let Ok(health) = self.health(id).await {
            let warming = !health.ready && !health.draining;
            self.record(health);
            return Ok(if warming {
                Wake::Warming
            } else {
                Wake::Reachable
            });
        }
        if record::Record::read(settings)?.is_some_and(|record| record.warming(settings)) {
            return Ok(Wake::Warming);
        }
        if !available(server.address, server.control) {
            return Ok(Wake::Unavailable);
        }
        process.launch(settings, lease)?;
        eprintln!("Started managed Loom server {id}");
        Ok(Wake::Warming)
    }
}

fn available(game: SocketAddr, control: SocketAddr) -> bool {
    TcpListener::bind(game).is_ok() && TcpListener::bind(control).is_ok()
}
