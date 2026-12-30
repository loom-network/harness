use super::Session;
use anyhow::Result;
impl Session {
    pub(in crate::proxy) async fn backend_ui(&mut self, packet: &[u8]) -> Result<()> {
        match packet[0] {
            0x33 | 0x23 => {
                self.close_menu().await?;
                let id = crate::protocol::packet::Fields::new(&packet[1..]).int()?;
                self.ui.backend_window = u8::try_from(id).ok();
            }
            0x12 => self.ui.backend_window = None,
            0x09 => self.track_editor_block(packet)?,
            0x34 => self.sign_editor(packet),
            0x47 => self.clear_scene().await?,
            0x40 => self.ui.position = position(packet),
            _ => {}
        }
        Ok(())
    }

    pub(in crate::proxy) fn client_position(&mut self, packet: &[u8]) {
        if matches!(packet[0], 0x1a | 0x1b) {
            self.ui.position = position(packet);
        }
    }
}

fn position(packet: &[u8]) -> Option<[f64; 3]> {
    let mut value = [0.0; 3];
    for (index, coordinate) in value.iter_mut().enumerate() {
        let start = 1 + index * 8;
        *coordinate = f64::from_be_bytes(packet.get(start..start + 8)?.try_into().ok()?);
        if !coordinate.is_finite() {
            return None;
        }
    }
    Some(value)
}
