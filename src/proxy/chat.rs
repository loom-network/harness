use super::session::Session;
use crate::protocol::packet::{Fields, string, varint};
use anyhow::Result;

const CHANNEL: &str = "harness:private_chat";

impl Session {
    pub(super) fn supports(&self, feature: &str) -> bool {
        // Capabilities belong to the admitted server instance, even when a health poll expires.
        self.backend.capabilities.iter().any(|name| name == feature)
    }

    // Only the proxy can send private chat. The active admission binds it to one connection.
    pub(super) fn reserved_channel(packet: &[u8]) -> Result<bool> {
        Ok(packet[0] == 0x12 && Fields::new(&packet[1..]).string(256)? == CHANNEL)
    }

    pub(super) async fn consumed_chat(&mut self, packet: &[u8]) -> Result<()> {
        match packet[0] {
            6 if self.supports("private_chat") => {
                let mut private = vec![0x12];
                string(CHANNEL, &mut private);
                private.extend_from_slice(self.backend.admission.ticket.as_bytes());
                private.extend_from_slice(&packet[1..]);
                self.backend.link.send(&private).await?;
            }
            5 => {
                // Proxy arguments are unsigned. Preserve the acknowledgment offset from a
                // signed-format command, even when it has no signed arguments.
                let mut fields = Fields::new(&packet[1..]);
                fields.string(1024)?;
                fields.take(16)?;
                if fields.int()? == 0 {
                    let offset = fields.int()?;
                    if offset > 0 {
                        let mut ack = vec![3];
                        varint(offset, &mut ack);
                        self.backend.link.send(&ack).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
