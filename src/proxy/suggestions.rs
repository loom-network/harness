use super::session::Session;
use crate::protocol::packet::{Fields, string, varint};
use anyhow::Result;
use harness_commands::Suggestions;
use std::collections::BTreeMap;

pub(super) type Pending = BTreeMap<usize, Suggestions>;

impl Session {
    pub(super) async fn suggest(&mut self, packet: &[u8]) -> Result<bool> {
        let mut fields = Fields::new(&packet[1..]);
        let id = fields.int()?;
        let line = fields.string(32767)?;
        fields.finish()?;
        self.suggestions.remove(&id);
        let tree = &self.network.commands;
        let context = self.command_context(line).await;
        if let Some(response) = harness_commands::complete(packet, tree, &context)? {
            self.client.send(&response).await?;
            return Ok(true);
        }
        // A partial root can match both proxy and backend commands. Retain the
        // backend transaction so its range and tooltip payloads survive intact.
        if !line.contains(char::is_whitespace) && self.suggestions.len() < 64 {
            let roots = tree.suggest(line, &context);
            if !roots.values.is_empty() {
                self.suggestions.insert(id, roots);
            }
        }
        Ok(false)
    }

    pub(super) fn merge_suggestions(&mut self, packet: Vec<u8>) -> Result<Vec<u8>> {
        let mut fields = Fields::new(&packet[1..]);
        let id = fields.int()?;
        let Some(roots) = self.suggestions.remove(&id) else {
            return Ok(packet);
        };
        let start = fields.int()?;
        let length = fields.int()?;
        let count = fields.int()?;
        if count > 0 && (start != roots.start || length != roots.length) {
            return Ok(packet);
        }
        let mut merged = vec![0x10];
        for value in [id, roots.start, roots.length, count + roots.values.len()] {
            varint(value, &mut merged);
        }
        for root in roots.values {
            string(&root, &mut merged);
            merged.push(0);
        }
        merged.extend_from_slice(fields.rest());
        Ok(merged)
    }
}
