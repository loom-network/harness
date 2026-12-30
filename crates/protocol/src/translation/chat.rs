use super::Target;
use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

const SIGNATURE_BYTES: usize = 256;

#[derive(Default)]
pub(super) struct ChatIndex(usize);

impl ChatIndex {
    pub(super) fn add_to(&mut self, frame: &[u8]) -> Result<Vec<u8>> {
        ensure!(self.0 <= i32::MAX as usize, "Chat packet index exhausted");
        let mut output = vec![frame[0]];
        varint(self.0, &mut output);
        output.extend_from_slice(&frame[1..]);
        self.0 += 1;
        Ok(output)
    }
}

pub(super) fn serverbound(payload: &[u8], target: Target, command: bool) -> Result<&[u8]> {
    let mut fields = Fields::new(payload);
    fields.string(if command { 32767 * 3 } else { 256 * 3 })?;
    fields.take(16)?; // Timestamp and salt.
    if command {
        let count = fields.int()?;
        ensure!(count <= 8, "Too many command argument signatures");
        for _ in 0..count {
            fields.string(16 * 3)?;
            fields.take(SIGNATURE_BYTES)?;
        }
    } else {
        let signed = fields.byte()?;
        ensure!(signed <= 1, "Invalid chat signature flag");
        if signed == 1 {
            fields.take(SIGNATURE_BYTES)?;
        }
    }
    fields.int()?; // Last-seen offset.
    fields.take(3)?; // Last-seen acknowledgements.
    let legacy_len = payload.len() - fields.rest().len();
    if target >= Target::Java1215 {
        fields.byte()?; // The 1.21.1 acknowledgement format ends at the bitset.
    }
    fields.finish()?;
    Ok(&payload[..legacy_len])
}

#[cfg(test)]
mod tests {
    use super::{super::*, *};
    use crate::packet::string;

    #[test]
    fn signed_fields_survive_every_serverbound_bridge() -> Result<()> {
        for target in [
            Target::Java1213,
            Target::Java1214,
            Target::Java1215,
            Target::Java1216,
            Target::Java1218,
            Target::Java1219,
            Target::Java12111,
            Target::Java261,
            Target::Java262,
            Target::Java263,
            Target::Java264,
            Target::Java2641,
        ] {
            for (raw_id, id, command) in [(0x07, 0x05, true), (0x08, 0x06, false)] {
                let mut legacy = vec![id];
                string(if command { "msg Bob hello" } else { "hello" }, &mut legacy);
                legacy.extend(123_456_i64.to_be_bytes());
                legacy.extend(789_012_i64.to_be_bytes());
                legacy.push(1);
                if command {
                    string("message", &mut legacy);
                }
                legacy.extend(0..=255);
                legacy.extend([3, 2, 1, 0]);
                // Canonical packet ids allow the same body to be exercised for all targets.
                let mut canonical = legacy.clone();
                canonical[0] = raw_id;
                if target >= Target::Java1215 {
                    assert!(
                        target
                            .translate(Phase::Play, Flow::Serverbound, &canonical)
                            .is_err()
                    );
                    canonical.push(90);
                }
                assert_eq!(
                    target.translate(Phase::Play, Flow::Serverbound, &canonical)?,
                    Some(legacy)
                );
            }
        }
        Ok(())
    }

    #[test]
    fn chat_indices_restart_with_the_backend_play_session() -> Result<()> {
        let packet = [0x3a, 39, 112, 225];
        let mut state = ClientboundState::default();
        for target in [
            Target::Java1215,
            Target::Java1216,
            Target::Java12111,
            Target::Java2641,
        ] {
            state.reset_world();
            for index in 0..2 {
                let frame = state.publish(target, Phase::Play, &packet)?;
                assert_eq!(&frame[1..], &[index, 39, 112, 225]);
            }
        }
        assert_eq!(
            &state.publish(Target::Java1214, Phase::Play, &packet)?[1..],
            &packet[1..]
        );
        Ok(())
    }
}
