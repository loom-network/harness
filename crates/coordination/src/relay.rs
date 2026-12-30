use super::{Identity, Presence};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct Notice {
    pub owner: String,
    pub payload: serde_json::Value,
    pub targets: Option<Vec<Uuid>>,
    pub server: Option<String>,
    pub exclude: Vec<Uuid>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Relay {
    pending: HashMap<Uuid, VecDeque<(u64, Notice)>>,
}

impl Relay {
    pub fn enqueue(
        &mut self,
        now: u64,
        sender: Identity,
        peers: &HashMap<Uuid, Presence>,
        message: Notice,
    ) -> Result<usize> {
        ensure!(
            message.owner.len() <= 64
                && !message.owner.is_empty()
                && message.payload.to_string().len() <= 8192
                && message.exclude.len() <= 512
                && message.targets.as_ref().is_none_or(|ids| ids.len() <= 512),
            "Invalid relay message"
        );
        self.pending.retain(|_, messages| {
            messages.retain(|(expires, _)| *expires > now);
            !messages.is_empty()
        });
        let mut count = 0;
        for peer in peers.values() {
            if peer.id.proxy == sender.proxy
                || peer.server.is_empty()
                || message.server.as_ref().is_some_and(|s| s != &peer.server)
                || message
                    .targets
                    .as_ref()
                    .is_some_and(|ids| !ids.contains(&peer.id.player))
                || message.exclude.contains(&peer.id.player)
            {
                continue;
            }
            let queue = self.pending.entry(peer.id.session).or_default();
            if queue.len() < 16 && count < 512 {
                queue.push_back((now + 5, message.clone()));
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn take(&mut self, now: u64, session: Uuid) -> Vec<Notice> {
        self.pending
            .remove(&session)
            .into_iter()
            .flatten()
            .filter_map(|(expires, message)| (expires > now).then_some(message))
            .collect()
    }
}
