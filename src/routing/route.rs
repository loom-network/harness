use crate::routing::control::{Health, Network, SpawnPoint};
use std::collections::HashSet;
use uuid::Uuid;

pub struct Candidate {
    pub id: String,
    pub health: Health,
    pub spawn: Option<SpawnPoint>,
    score: f64,
}

fn preferred_spawn(health: &Health) -> Option<SpawnPoint> {
    health
        .spawns
        .iter()
        .filter(|point| point.ready && !point.overloaded && point.occupied < point.capacity)
        .min_by(|a, b| a.p95.total_cmp(&b.p95))
        .cloned()
}

impl Network {
    pub(crate) fn route_contains(&self, target: &str, server: &str) -> bool {
        self.direct_targets(target).iter().any(|id| id == server)
    }

    pub(super) fn direct_targets<'a>(&'a self, target: &'a str) -> &'a [String] {
        if let Some(members) = self
            .config
            .ordered_routes
            .get(target)
            .or_else(|| self.config.groups.get(target))
        {
            return members;
        }
        self.config
            .servers
            .get_key_value(target)
            .map_or(&[], |(id, _)| std::slice::from_ref(id))
    }

    pub fn route(&self, host: &str) -> &str {
        self.config
            .hosts
            .get(host)
            .map(String::as_str)
            .or(self.config.default_route.as_deref())
            .unwrap_or(&self.config.lobby)
    }

    fn candidate(&self, id: &str, player: Uuid, current: Option<&str>) -> Option<Candidate> {
        if current == Some(id)
            || self.config.servers[id]
                .permission
                .as_ref()
                .is_some_and(|grant| !self.can_join(player, id, grant))
        {
            return None;
        }
        let (health, pressure) = self.sample(id)?;
        let used = health.players + health.reserved;
        if !health.ready || health.draining || used >= health.capacity {
            return None;
        }
        let server = &self.config.servers[id];
        let spawn = if server.placement {
            Some(preferred_spawn(&health)?)
        } else {
            None
        };
        let score = pressure + 20.0 * f64::from(used) / f64::from(health.capacity);
        Some(Candidate {
            id: id.into(),
            health,
            spawn,
            score,
        })
    }

    pub fn refresh_spawn(
        &self,
        previous: &Candidate,
        player: Uuid,
        current: Option<&str>,
    ) -> Option<Candidate> {
        let old = previous.spawn.as_ref()?;
        let mut next = self.candidate(&previous.id, player, current)?;
        next.health
            .spawns
            .retain(|point| point.name != old.name || point.region != old.region);
        next.spawn = Some(preferred_spawn(&next.health)?);
        Some(next)
    }

    pub fn candidates(
        &self,
        target: &str,
        player: Uuid,
        current: Option<&str>,
        fallback: bool,
    ) -> Vec<Candidate> {
        if let Some(list) = self.config.ordered_routes.get(target) {
            return list
                .iter()
                .filter_map(|id| self.candidate(id, player, current))
                .collect();
        }
        let mut queue = self.direct_targets(target).to_vec();
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        while !queue.is_empty() {
            let mut next = Vec::new();
            let mut batch = Vec::new();
            for id in queue {
                let Some(server) = self.config.servers.get(&id) else {
                    continue;
                };
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(candidate) = self.candidate(&id, player, current) {
                    batch.push(candidate);
                }
                if fallback {
                    next.extend(server.fallback.iter().cloned());
                }
            }
            batch.sort_by(|a, b| a.score.total_cmp(&b.score));
            result.extend(batch);
            queue = next;
        }
        result
    }

    pub fn available(&self, player: Uuid) -> String {
        self.config
            .servers
            .keys()
            .filter(|id| self.candidate(id, player, None).is_some())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}
