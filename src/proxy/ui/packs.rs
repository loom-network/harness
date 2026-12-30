use super::Session;
use crate::protocol::packet::{Fields, string};
use anyhow::{Result, ensure};
use harness_ui::image::Pack;
use uuid::Uuid;

pub(super) struct Active {
    owner: String,
    packet: Vec<u8>,
}

fn encode(pack: &Pack) -> Result<Vec<u8>> {
    let url = reqwest::Url::parse(&pack.url)?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && pack.url.len() <= 2048,
        "Invalid pack URL"
    );
    ensure!(
        pack.sha1.len() == 40 && pack.sha1.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid SHA-1"
    );
    let mut packet = vec![0x46];
    packet.extend_from_slice(pack.id.as_bytes());
    string(&pack.url, &mut packet);
    string(&pack.sha1.to_ascii_lowercase(), &mut packet);
    packet.extend([u8::from(pack.required), u8::from(pack.prompt.is_some())]);
    if let Some(text) = &pack.prompt {
        harness_protocol::presentation::component(text, &mut packet)?;
    }
    Ok(packet)
}

impl Session {
    pub(super) async fn offer_pack(&mut self, owner: String, pack: Pack) -> Result<()> {
        if self.ui.packs.len() >= 16 || self.ui.packs.contains_key(&pack.id) {
            return Ok(());
        }
        let packet = match encode(&pack) {
            Ok(packet) => packet,
            Err(error) => {
                eprintln!("Invalid resource pack by {owner}: {error}");
                return Ok(());
            }
        };
        self.client.send(&packet).await?;
        self.ui.packs.insert(pack.id, Active { owner, packet });
        Ok(())
    }

    pub(super) async fn remove_ui_pack(&mut self, owner: &str, id: Uuid) -> Result<()> {
        if self
            .ui
            .packs
            .get(&id)
            .is_some_and(|pack| pack.owner == owner)
        {
            let mut packet = vec![0x45, 1];
            packet.extend_from_slice(id.as_bytes());
            self.client.send(&packet).await?;
            self.ui.packs.remove(&id);
        }
        Ok(())
    }

    pub(in crate::proxy) async fn clear_ui_packs(&mut self) -> Result<()> {
        for (id, _) in self.ui.packs.drain() {
            let mut packet = vec![0x45, 1];
            packet.extend_from_slice(id.as_bytes());
            self.client.send(&packet).await?;
        }
        self.ui.maps.clear();
        Ok(())
    }

    pub(in crate::proxy) async fn restore_ui_packs(&mut self) -> Result<()> {
        for pack in self.ui.packs.values() {
            self.client.send(&pack.packet).await?;
        }
        Ok(())
    }

    pub(in crate::proxy) async fn pack_packet(&mut self, packet: &[u8]) -> Result<bool> {
        if packet[0] != 0x2b || packet.len() < 18 {
            return Ok(false);
        }
        let id = Uuid::from_slice(&packet[1..17])?;
        let Some(pack) = self.ui.packs.get(&id) else {
            return Ok(false);
        };
        let owner = pack.owner.clone();
        let code = Fields::new(&packet[17..]).int()?;
        let status = match code {
            0 => "loaded",
            1 => "declined",
            2 => "failed_download",
            3 => "accepted",
            4 => "downloaded",
            5 => "invalid_url",
            6 => "failed_reload",
            7 => "discarded",
            _ => return Ok(true),
        };
        if !matches!(code, 0 | 3 | 4) {
            self.ui.packs.remove(&id);
        }
        let output = self
            .network
            .owned_event(
                &self.player,
                &self.backend.id,
                &owner,
                harness_extension_api::Event::PackStatus,
                &format!("{id} {status}"),
            )
            .await;
        self.apply(output).await?;
        Ok(true)
    }
}
