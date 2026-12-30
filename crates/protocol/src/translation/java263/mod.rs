mod enchantments;
mod input;
mod mode;
mod motion;
mod packets;
pub(super) mod registry;

use super::Phase;
use crate::packet::{Fields, varint};
use anyhow::{Context, Result};

pub(super) fn publish(phase: Phase, frame: Vec<u8>) -> Result<Vec<u8>> {
    let ids = match phase {
        Phase::Login => return Ok(frame),
        Phase::Configuration => packets::CLIENTBOUND_CONFIGURATION,
        Phase::Play => packets::CLIENTBOUND_PLAY,
    };
    let mut fields = Fields::new(&frame);
    let before = fields.int()?;
    let so_far = fields.rest();
    let after = ids.get(before).context("Unknown 26.2 clientbound packet")?;
    let mut output = Vec::with_capacity(frame.len() + 8);
    varint(usize::try_from(*after)?, &mut output);
    match (phase, before) {
        (Phase::Configuration, 0x07) => registry::rewrite(so_far, &mut output)?,
        (Phase::Play, 0x31) => mode::rewrite(so_far, &mut output, true)?,
        (Phase::Play, 0x52) => mode::rewrite(so_far, &mut output, false)?,
        (Phase::Play, 0x35) => motion::relative(so_far, &mut output, false)?,
        (Phase::Play, 0x36) => motion::relative(so_far, &mut output, true)?,
        (Phase::Play, 0x38) => motion::rotate(so_far, &mut output)?,
        (Phase::Play, 0x23) => motion::synchronize(so_far, &mut output)?,
        _ => output.extend_from_slice(so_far),
    }
    Ok(output)
}

#[test]
fn converts_a_previous_protocol_respawn_by_its_wire_id() -> Result<()> {
    let mut frame = vec![0x52, 0];
    crate::packet::string("minecraft:overworld", &mut frame);
    frame.extend([0; 8]);
    frame.extend([1, 255, 0, 1, 0, 0, 63, 0]);
    let output = publish(Phase::Play, frame)?;
    assert_eq!(output[0], 0x54);
    assert_eq!(&output[output.len() - 8..], &[1, 0, 0, 1, 0, 0, 63, 0]);
    Ok(())
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Option<Vec<u8>>> {
    match phase {
        Phase::Play => input::read(frame),
        Phase::Configuration | Phase::Login => Ok(Some(frame)),
    }
}
