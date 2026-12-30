use super::{Phase, java261, nbt};
use crate::packet::{Fields, string, varint};
use anyhow::{Context, Result};
use uuid::Uuid;

const LOGIN_FINISHED: usize = 2;
const PLAY_LOGIN: usize = 0x31;
const PLAY_TEAM: usize = 0x6d;

pub(super) fn metadata_indices(legacy_type: usize) -> &'static [i8] {
    match legacy_type {
        // Magma cubes and slimes gained two age fields before their size.
        67 | 93 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 18],
        _ => java261::metadata_indices::indices(legacy_type),
    }
}

pub(super) fn publish(phase: Phase, mut frame: Vec<u8>, encrypted: bool) -> Result<Vec<u8>> {
    let mut fields = Fields::new(&frame);
    match (phase, fields.int()?) {
        (Phase::Login, LOGIN_FINISHED) => frame.extend(Uuid::new_v4().as_bytes()),
        (Phase::Play, PLAY_LOGIN) => {
            let flag = frame.pop().context("Missing gameplay login flags")?;
            frame.extend([u8::from(encrypted), flag]);
        }
        (Phase::Play, PLAY_TEAM) => return team(fields),
        _ => {}
    }
    Ok(frame)
}

fn team(mut fields: Fields<'_>) -> Result<Vec<u8>> {
    let name = fields.string(32767)?;
    let mode = fields.byte()?;
    let mut output = Vec::with_capacity(fields.rest().len() + name.len() + 6);
    varint(PLAY_TEAM, &mut output);
    string(name, &mut output);
    output.push(mode);
    if matches!(mode, 0 | 2) {
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
        let flags = fields.byte()?;
        let visibility = fields.int()?;
        let collision = fields.int()?;
        let color = fields.int()?;
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
        varint(visibility, &mut output);
        varint(collision, &mut output);
        output.push(u8::from(color < 16));
        if color < 16 {
            varint(color, &mut output);
        }
        output.push(flags);
    }
    output.extend_from_slice(fields.rest());
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_team_options_after_the_prefix_and_suffix() -> Result<()> {
        let mut frame = vec![PLAY_TEAM as u8];
        string("hub", &mut frame);
        frame.push(0);
        frame.extend([8, 0, 1, b'D', 3, 1, 2, 15, 8, 0, 1, b'P', 8, 0, 1, b'S', 0]);
        let output = publish(Phase::Play, frame, false)?;
        let mut fields = Fields::new(&output);
        assert_eq!(fields.int()?, PLAY_TEAM);
        assert_eq!(fields.string(16)?, "hub");
        assert_eq!(fields.byte()?, 0);
        assert_eq!(nbt::anonymous(&mut fields)?, [8, 0, 1, b'D']);
        assert_eq!(nbt::anonymous(&mut fields)?, [8, 0, 1, b'P']);
        assert_eq!(nbt::anonymous(&mut fields)?, [8, 0, 1, b'S']);
        assert_eq!(fields.rest(), [1, 2, 1, 15, 3, 0]);
        Ok(())
    }
}
