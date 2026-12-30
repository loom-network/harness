use crate::operations::telemetry::Trace;
use crate::operations::telemetry::routing::{Consideration, Eligibility};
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

    fn candidate(
        &self,
        id: &str,
        player: Uuid,
        current: Option<&str>,
    ) -> Result<Candidate, Eligibility> {
        if current == Some(id) {
            return Err(Eligibility::CurrentServer);
        }
        if self.config.servers[id]
            .permission
            .as_ref()
            .is_some_and(|grant| !self.can_join(player, id, grant))
        {
            return Err(Eligibility::PermissionDenied);
        }
        let (health, pressure) = self.sample(id).ok_or(Eligibility::NoFreshHealth)?;
        let used = health.players + health.reserved;
        if health.draining {
            return Err(Eligibility::Draining);
        }
        if !health.ready {
            return Err(Eligibility::Warming);
        }
        if used >= health.capacity {
            return Err(Eligibility::Full);
        }
        let server = &self.config.servers[id];
        let spawn = if server.placement {
            Some(preferred_spawn(&health).ok_or(Eligibility::NoSpawn)?)
        } else {
            None
        };
        let score = pressure + 20.0 * f64::from(used) / f64::from(health.capacity);
        Ok(Candidate {
            id: id.into(),
            health,
            spawn,
            score,
        })
    }

    fn considered_candidate(
        &self,
        id: &str,
        player: Uuid,
        current: Option<&str>,
        tier: usize,
        trace: &mut Option<&mut Trace>,
    ) -> Option<Candidate> {
        let result = self.candidate(id, player, current);
        if let Some(trace) = trace.as_deref_mut() {
            trace.considered(Consideration {
                server: id.into(),
                tier,
                eligibility: result
                    .as_ref()
                    .map_or_else(|reason| *reason, |_| Eligibility::Eligible),
                score: result.as_ref().ok().map(|candidate| candidate.score),
            });
        }
        result.ok()
    }

    pub fn refresh_spawn(
        &self,
        previous: &Candidate,
        player: Uuid,
        current: Option<&str>,
    ) -> Option<Candidate> {
        let old = previous.spawn.as_ref()?;
        let mut next = self.candidate(&previous.id, player, current).ok()?;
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
        self.route_candidates(target, player, current, fallback, None)
    }

    pub(crate) fn route_candidates(
        &self,
        target: &str,
        player: Uuid,
        current: Option<&str>,
        fallback: bool,
        mut trace: Option<&mut Trace>,
    ) -> Vec<Candidate> {
        if let Some(list) = self.config.ordered_routes.get(target) {
            return list
                .iter()
                .enumerate()
                .filter_map(|(tier, id)| {
                    self.considered_candidate(id, player, current, tier, &mut trace)
                })
                .collect();
        }
        let mut queue = self.direct_targets(target).to_vec();
        if queue.is_empty()
            && let Some(trace) = trace.as_deref_mut()
        {
            trace.considered(Consideration {
                server: target.chars().take(64).collect(),
                tier: 0,
                eligibility: Eligibility::UnknownRoute,
                score: None,
            });
        }
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut tier = 0;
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
                if let Some(candidate) =
                    self.considered_candidate(&id, player, current, tier, &mut trace)
                {
                    batch.push(candidate);
                }
                if fallback {
                    next.extend(server.fallback.iter().cloned());
                }
            }
            batch.sort_by(|a, b| a.score.total_cmp(&b.score));
            result.extend(batch);
            queue = next;
            tier += 1;
        }
        result
    }

    pub fn available(&self, player: Uuid) -> String {
        self.config
            .servers
            .keys()
            .filter(|id| self.candidate(id, player, None).is_ok())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}
