use super::{MAX_PLAYERS, PER_PLAYER, Telemetry};
use harness_commands::{Context, Dispatcher};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Clone, Serialize)]
pub struct Denial {
    command: String,
    permission: String,
    server: String,
    reason: &'static str,
    time: u64,
}

impl Telemetry {
    pub fn denied(
        &self,
        player: Uuid,
        server: &str,
        commands: &Dispatcher,
        line: &str,
        context: &Context,
    ) -> Option<Denial> {
        let mut words = line.split_whitespace();
        let root = words.next()?;
        let mut node = commands.roots.get(root)?;
        let mut command = node.name.clone();
        // Keep registered literals only. Denials can contain passwords, private chat and device codes.
        while node.can_use(context) {
            let Some(word) = words.next() else { break };
            let Some(child) = node
                .children
                .iter()
                .find(|child| child.argument.is_none() && child.name == word)
            else {
                break;
            };
            command.push(' ');
            command.push_str(&child.name);
            node = child;
        }
        let permission = node.permission.clone().unwrap_or_default();
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let mut state = self.0.lock().unwrap();
        if state.denied.len() >= MAX_PLAYERS
            && !state.denied.contains_key(&player)
            && let Some(old) = state
                .denied
                .iter()
                .min_by_key(|(_, entries)| entries.back().map(|d| d.time))
                .map(|(key, _)| *key)
        {
            state.denied.remove(&old);
        }
        let entries = state.denied.entry(player).or_default();
        if entries.len() >= PER_PLAYER {
            entries.pop_front();
        }
        let denied = Denial {
            command,
            permission,
            server: server.into(),
            reason: "Permission denied",
            time,
        };
        entries.push_back(denied.clone());
        Some(denied)
    }

    pub fn denials(&self, player: Uuid) -> Vec<Denial> {
        self.0
            .lock()
            .unwrap()
            .denied
            .get(&player)
            .into_iter()
            .flatten()
            .rev()
            .cloned()
            .collect()
    }
}
