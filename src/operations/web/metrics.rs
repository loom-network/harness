use super::App;
use crate::routing::control::Network;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use uuid::Uuid;

pub(crate) fn sample(network: &Network) -> Value {
    let servers: Vec<_> = network
        .config
        .servers
        .keys()
        .filter_map(|id| {
            let (h, _) = network.sample(id)?;
            Some(json!({"id":id, "tps":h.tps, "mspt":h.mspt, "players":h.players, "ready":h.ready}))
        })
        .collect();
    let players: Vec<_> = network
        .telemetry
        .sessions()
        .into_iter()
        .map(|p| {
            json!({
                "name":p.name, "server":p.server
            })
        })
        .collect();
    json!({"servers":servers,"addons":network.extensions.stats(),"players":players})
}

impl App {
    pub(super) fn metrics(&self, network: &Network, request: Option<Option<Uuid>>) -> Value {
        let servers: Vec<_> = network.config.servers.keys().map(|id| {
            let Some((h, _)) = network.sample(id) else {
                return json!({"id":id, "ready":false, "draining":false, "players":0, "capacity":0,
                    "reserved":0, "tps":0, "mspt":0, "p95":0, "workers":0, "queue":0, "overloaded":0});
            };
            json!({
                "id":id, "ready":h.ready, "draining":h.draining, "players":h.players, "capacity":h.capacity,
                "reserved":h.reserved, "tps":h.tps, "mspt":h.mspt, "p95":h.p95, "workers":h.configured_workers,
                "queue":h.queue, "overloaded":h.overloaded_regions
            })
        }).collect();
        let mut players = Vec::new();
        let mut addons = Vec::new();
        let mut transfers = Vec::new();
        if let Some(request) = request {
            players = network.telemetry.sessions().into_iter().map(|p| json!({
                "id":p.player, "name":p.name, "server":p.server, "region":p.info.region, "queue":p.queue
            })).collect();
            addons = network.extensions.stats();
            if let Some(id) = request {
                transfers = network
                    .telemetry
                    .history(id)
                    .iter()
                    .map(|r| r.summary())
                    .collect();
            }
        }
        json!({
            "revision":network.revision, "lobby":network.config.lobby, "draining":self.runtime.draining.load(Ordering::Acquire),
            "servers":servers, "players":players, "addons":addons, "transfers":transfers
        })
    }
}
