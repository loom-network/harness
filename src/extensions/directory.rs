use crate::routing::{backend::Player, control::Network};
use harness_extension_api::{Directory, ServerInfo};

impl Network {
    pub(super) fn directory(&self, player: &Player) -> Directory {
        let viewer = player.profile.player;
        let servers = self
            .config
            .servers
            .iter()
            .map(|(id, server)| {
                let sample = self.sample(id);
                let health = sample.as_ref().map(|(health, _)| health);
                ServerInfo {
                    id: id.clone(),
                    tags: server.tags.clone(),
                    protocol: health.map_or(0, |h| h.protocol),
                    ready: health.is_some_and(|h| h.ready),
                    draining: health.is_some_and(|h| h.draining),
                    eligible: !self.candidates(id, viewer, None, false).is_empty(),
                    players: health.map_or(0, |h| h.players),
                    capacity: health.map_or(0, |h| h.capacity),
                    reserved: health.map_or(0, |h| h.reserved),
                    tps: health.map_or(0.0, |h| h.tps),
                    mspt: health.map_or(0.0, |h| h.mspt),
                    p95: health.map_or(0.0, |h| h.p95),
                    queue: health.map_or(0, |h| h.queue),
                    overloaded_regions: health.map_or(0, |h| h.overloaded_regions),
                    spawns: health
                        .into_iter()
                        .flat_map(|h| &h.spawns)
                        .filter(|p| p.ready && !p.overloaded && p.occupied < p.capacity)
                        .map(|p| p.name.clone())
                        .collect(),
                }
            })
            .collect();
        let players = self
            .telemetry
            .sessions()
            .into_iter()
            .map(|s| s.info)
            .collect();
        Directory {
            revision: self.revision,
            lobby: self.config.lobby.clone(),
            locale: player.locale.clone(),
            settings: player.settings.clone(),
            previous_server: player.previous_server.clone(),
            players,
            servers,
            groups: self.config.groups.clone(),
            modes: self.config.modes.clone(),
            aliases: self.config.hosts.clone(),
        }
    }
}
