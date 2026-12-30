use super::session::Session;
use crate::protocol::packet::{Fields, string};
use crate::routing::backend::Prepared;
use anyhow::Result;
use std::time::Duration;

impl Session {
    pub(super) async fn stage_pack(&mut self, prepared: &mut Prepared) -> Result<bool> {
        let Some(pack) = &prepared.required_pack else {
            return Ok(true);
        };
        let mut offer = vec![0x46];
        offer.extend_from_slice(pack.id.as_bytes());
        string(&pack.url, &mut offer);
        string(&pack.hash, &mut offer);
        // Keep the source playable if the player declines the destination pack.
        offer.extend_from_slice(&[0, 0]);
        self.client.send(&offer).await?;
        prepared.staged_pack = true;
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                tokio::select! {
                    data = self.client.read_game() => {
                        let packet = data?;
                        if packet[0] == 0x2b && packet.get(1..17) == Some(pack.id.as_bytes().as_slice()) {
                            match Fields::new(&packet[17..]).int()? {
                                0 => return Ok(true),
                                3 | 4 => continue,
                                _ => return Ok(false),
                            }
                        }
                        if !self.pack_packet(&packet).await? { self.backend.link.send(&packet).await?; }
                    }
                    data = self.backend.link.read() => self.client.send(&data?).await?,
                }
            }
        }).await?
    }

    pub(super) async fn remove_pack(&mut self, prepared: &Prepared) -> Result<()> {
        if let Some(pack) = &prepared.required_pack {
            let mut packet = vec![0x45, 1];
            packet.extend_from_slice(pack.id.as_bytes());
            self.client.send(&packet).await?;
        }
        Ok(())
    }
}
