use super::Session;
use anyhow::{Context, Result, ensure};
use harness_protocol::{packet::varint, presentation};
use harness_ui::{Item, form::Input};
use serde::{Deserialize, de::DeserializeOwned};

#[derive(Deserialize)]
pub(super) struct Sign {
    position: i64,
    original: usize,
    sign: usize,
}

impl Sign {
    fn block(&self, state: usize) -> Vec<u8> {
        let mut bytes = vec![9];
        bytes.extend_from_slice(&self.position.to_be_bytes());
        varint(state, &mut bytes);
        bytes
    }
}

impl Session {
    async fn editor_request<T: DeserializeOwned>(&self, operation: &str) -> Result<T> {
        let response: serde_json::Value = self
            .network
            .post(
                &self.backend.id,
                "/world",
                &serde_json::json!({
                    "admission": self.backend.admission,
                    "operation": { "type": operation }
                }),
            )
            .await?;
        let value = response.get("value").context("Editor unavailable")?;
        Ok(serde_json::from_value(value.clone())?)
    }

    pub(super) async fn virtual_editor(&mut self, input: &Input) -> Result<()> {
        if !self.supports("form_editors") {
            return Ok(());
        }
        if matches!(input, Input::Sign { .. }) {
            let sign: Sign = self.editor_request("form_sign").await?;
            let mut packet = vec![0x34];
            packet.extend_from_slice(&sign.position.to_be_bytes());
            packet.push(1);
            self.client.send(&sign.block(sign.sign)).await?;
            self.client.send(&packet).await?;
            let form = self.ui.form.as_mut().context("Missing form")?;
            form.sign = Some(packet[1..].try_into()?);
            form.virtual_sign = Some(sign);
        } else {
            let slot: u8 = self.editor_request("form_book").await?;
            ensure!(slot < 9, "Invalid selected slot");
            let book = Item::named("writable_book", String::new());
            self.client
                .send(&presentation::update(
                    0xfe,
                    0,
                    slot.into(),
                    &presentation::slot(&book)?,
                ))
                .await?;
            self.ui.form.as_mut().context("Missing form")?.book_slot = Some(slot);
        }
        Ok(())
    }

    pub(super) async fn restore_editor(&mut self) -> Result<()> {
        let Some(form) = self.ui.form.as_mut() else {
            return Ok(());
        };
        if let Some(sign) = form.virtual_sign.take() {
            self.client.send(&sign.block(sign.original)).await?;
        }
        if form.book_slot.take().is_some() {
            let restored: bool = self.editor_request("form_restore").await?;
            ensure!(restored, "Inventory refresh failed");
        }
        Ok(())
    }

    pub(super) fn track_editor_block(&mut self, packet: &[u8]) -> Result<()> {
        if let Some(sign) = self
            .ui
            .form
            .as_mut()
            .and_then(|state| state.virtual_sign.as_mut())
            && packet.get(1..9) == Some(&sign.position.to_be_bytes())
        {
            sign.original = harness_protocol::packet::Fields::new(&packet[9..]).int()?;
        }
        Ok(())
    }
}
