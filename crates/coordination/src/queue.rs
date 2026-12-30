use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

const RECONNECT_SECONDS: u64 = 60;
const MAX_WAITING_PLAYERS: usize = 4096;

#[derive(Deserialize, Serialize)]
pub enum QueueChange {
    Enter {
        route: String,
        source: String,
        timeout_seconds: u64,
    },
    Leave {
        ticket: Uuid,
    },
}

#[derive(Clone, Deserialize, Serialize)]
pub struct QueuePosition {
    pub ticket: Uuid,
    pub route: String,
    pub source: String,
    pub position: usize,
    pub deadline: u64,
}

#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    ticket: Uuid,
    route: String,
    source: String,
    sequence: u64,
    deadline: u64,
    reconnect_by: u64,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Queue {
    entries: HashMap<Uuid, Entry>,
    last_sequence: u64,
}

impl Queue {
    pub(super) fn expire(&mut self, now: u64) {
        self.entries
            .retain(|_, entry| entry.deadline > now && entry.reconnect_by > now);
    }

    pub(super) fn apply(
        &mut self,
        player: Uuid,
        change: QueueChange,
        now: u64,
    ) -> Result<Option<QueuePosition>> {
        match change {
            QueueChange::Enter {
                route,
                source,
                timeout_seconds,
            } => {
                ensure!(
                    valid_name(&route) && valid_name(&source),
                    "Invalid queue route"
                );
                ensure!(timeout_seconds != 0, "Invalid queue deadline");
                if self
                    .entries
                    .get(&player)
                    .is_none_or(|entry| entry.route != route)
                {
                    ensure!(
                        self.entries.len() < MAX_WAITING_PLAYERS
                            || self.entries.contains_key(&player),
                        "Route queues are full"
                    );
                    self.last_sequence = self
                        .last_sequence
                        .checked_add(1)
                        .context("Queue sequence exhausted")?;
                    self.entries.insert(
                        player,
                        Entry {
                            ticket: Uuid::new_v4(),
                            route,
                            source,
                            sequence: self.last_sequence,
                            deadline: now.saturating_add(timeout_seconds),
                            reconnect_by: now.saturating_add(RECONNECT_SECONDS),
                        },
                    );
                }
            }
            QueueChange::Leave { ticket } => {
                if self
                    .entries
                    .get(&player)
                    .is_some_and(|entry| entry.ticket == ticket)
                {
                    self.entries.remove(&player);
                }
            }
        }
        Ok(self.touch(player, now))
    }

    pub(super) fn touch(&mut self, player: Uuid, now: u64) -> Option<QueuePosition> {
        let entry = self.entries.get_mut(&player)?;
        entry.reconnect_by = now.saturating_add(RECONNECT_SECONDS);
        let entry = self.entries.get(&player)?;
        let ahead = self
            .entries
            .values()
            .filter(|other| other.route == entry.route && other.sequence < entry.sequence)
            .count();
        Some(QueuePosition {
            ticket: entry.ticket,
            route: entry.route.clone(),
            source: entry.source.clone(),
            position: ahead + 1,
            deadline: entry.deadline,
        })
    }
}

fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}
