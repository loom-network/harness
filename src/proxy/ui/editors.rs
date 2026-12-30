use super::Session;
use anyhow::{Result, ensure};
use harness_protocol::packet::Fields;
use harness_ui::form::Input;

impl Session {
    pub(super) fn sign_editor(&mut self, packet: &[u8]) {
        if let Some(active) = self.ui.form.as_mut()
            && let Some(field) = active.form.next(&active.values)
            && active.virtual_sign.is_none()
            && matches!(field.input, Input::Sign { .. })
        {
            active.sign = packet.get(1..10).and_then(|bytes| bytes.try_into().ok());
        }
    }

    pub(super) async fn editor_packet(&mut self, packet: &[u8]) -> Result<bool> {
        let Some(state) = self.ui.form.as_ref() else {
            return Ok(false);
        };
        let Some(field) = state.form.next(&state.values) else {
            return Ok(false);
        };
        if state.book_slot.is_some() {
            match packet[0] {
                0x39 | 0x38 => return Ok(true),
                0x0e | 0x24 | 0x2f | 0x32 => {
                    self.finish_form(Some("cancelled")).await?;
                    return Ok(packet[0] != 0x2f);
                }
                _ => {}
            }
        }
        let mut fields = Fields::new(&packet[1..]);
        let value = match (&field.input, packet[0]) {
            (Input::Sign { .. }, 0x35) => {
                if state
                    .sign
                    .as_ref()
                    .is_none_or(|pos| packet.get(1..10) != Some(pos.as_slice()))
                {
                    return Ok(true);
                }
                fields.take(9)?;
                let mut lines = Vec::new();
                for _ in 0..4 {
                    lines.push(fields.string(384)?);
                }
                fields.finish()?;
                lines.join("\n").trim_end_matches('\n').to_owned()
            }
            (Input::Book { .. }, 0x14) => {
                let slot = fields.int()?;
                if state
                    .book_slot
                    .is_some_and(|selected| usize::from(selected) != slot)
                {
                    return Ok(true);
                }
                let count = fields.int()?;
                ensure!((slot <= 8 || slot == 40) && count <= 100, "Invalid book");
                let mut pages = Vec::new();
                for _ in 0..count {
                    pages.push(fields.string(4096)?);
                }
                if fields.byte()? == 1 {
                    fields.string(128)?;
                }
                fields.finish()?;
                pages.join("\n")
            }
            (Input::Sign { .. } | Input::Book { .. }, 6) => {
                let input = fields.string(1024)?;
                if input.eq_ignore_ascii_case("cancel") {
                    self.finish_form(Some("cancelled")).await?;
                    return Ok(true);
                }
                input.to_owned()
            }
            _ => return Ok(false),
        };
        self.answer_form(&value).await?;
        Ok(true)
    }
}
