use super::control::{Admission, Health, Network};
use anyhow::{Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use uuid::Uuid;

#[cfg(test)]
mod tests;

#[derive(Default, Clone)]
pub struct Queue(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    holds: HashMap<String, Hold>,
    moving: HashMap<Uuid, Destination>,
}

struct Hold {
    boot: Uuid,
    pending: HashMap<Uuid, Destination>,
}

#[derive(Clone)]
pub struct Destination {
    pub name: String,
    pub boot: Uuid,
}

pub enum Move {
    Automatic,
    Hold,
    Target(Transfer),
}

pub struct Transfer {
    queue: Queue,
    ticket: Uuid,
    pub target: Destination,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.queue.0.lock().unwrap().moving.remove(&self.ticket);
    }
}

impl Queue {
    pub fn manual(&self, server: &str, boot: Uuid) {
        self.0.lock().unwrap().hold(server, boot);
    }

    pub fn clear(&self, server: &str) {
        self.0.lock().unwrap().holds.remove(server);
    }

    pub fn next(&self, server: &str, admission: &Admission) -> Move {
        let mut state = self.0.lock().unwrap();
        let Some(hold) = state.holds.get_mut(server) else {
            return Move::Automatic;
        };
        if hold.boot != admission.boot {
            return Move::Automatic;
        }
        let Some(target) = hold.pending.remove(&admission.ticket) else {
            return Move::Hold;
        };
        state.moving.insert(admission.ticket, target.clone());
        Move::Target(Transfer {
            queue: self.clone(),
            ticket: admission.ticket,
            target,
        })
    }

    pub fn batch(
        &self,
        network: &Network,
        source: &Health,
        destination: &Health,
        limit: usize,
    ) -> Result<(usize, usize)> {
        ensure!(
            (1..=16).contains(&limit) && source.id != destination.id,
            "Choose a different target and a batch of 1–16 players."
        );
        ensure!(source.draining, "Drain the source server first.");
        ensure!(
            destination.ready
                && !destination.draining
                && !network.config.servers[&destination.id].reconnect_only,
            "Destination is not accepting transfers."
        );
        let mut state = self.0.lock().unwrap();
        let players = network.telemetry.sessions();
        let live: HashSet<_> = players.iter().map(|player| player.ticket()).collect();
        state.prune(&live, destination);
        let target = Destination {
            name: destination.id.clone(),
            boot: destination.boot,
        };
        let capacity = (destination
            .capacity
            .saturating_sub(destination.players.saturating_add(destination.reserved))
            as usize)
            .saturating_sub(state.reserved(&target));
        let pending = state
            .holds
            .get(&source.id)
            .filter(|hold| hold.boot == source.boot);
        let mut queued = Vec::new();
        let mut remaining = 0;
        for player in players.iter().filter(|player| player.server == source.id) {
            let ticket = player.ticket();
            if pending.is_some_and(|hold| hold.pending.contains_key(&ticket))
                || state.moving.contains_key(&ticket)
            {
                continue;
            }
            if queued.len() < limit.min(capacity)
                && !network
                    .candidates(&destination.id, player.player, Some(&source.id), false)
                    .is_empty()
            {
                queued.push(ticket);
            } else {
                remaining += 1;
            }
        }
        ensure!(
            !queued.is_empty() || remaining == 0 || capacity > 0,
            "Destination is full."
        );
        let count = queued.len();
        if count > 0 {
            let hold = state.hold(&source.id, source.boot);
            hold.pending
                .extend(queued.into_iter().map(|ticket| (ticket, target.clone())));
        }
        Ok((count, remaining))
    }
}

impl State {
    fn hold(&mut self, server: &str, boot: Uuid) -> &mut Hold {
        let hold = self.holds.entry(server.into()).or_insert_with(|| Hold {
            boot,
            pending: HashMap::new(),
        });
        if hold.boot != boot {
            hold.boot = boot;
            hold.pending.clear();
        }
        hold
    }

    fn prune(&mut self, live: &HashSet<Uuid>, destination: &Health) {
        for hold in self.holds.values_mut() {
            hold.pending.retain(|ticket, target| {
                live.contains(ticket)
                    && (target.name != destination.id || target.boot == destination.boot)
            });
        }
    }

    fn reserved(&self, target: &Destination) -> usize {
        self.holds
            .values()
            .flat_map(|hold| hold.pending.values())
            .chain(self.moving.values())
            .filter(|entry| entry.name == target.name && entry.boot == target.boot)
            .count()
    }
}
