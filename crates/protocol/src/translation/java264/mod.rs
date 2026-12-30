pub(super) mod arguments;
mod motion;
mod packets;
pub(super) mod tags;
mod world;

use super::Phase;
use crate::packet::{Fields, varint};
use anyhow::{Context, Result};

pub(super) const REGISTRIES: &[&[u8]] = &[
    include_bytes!("../../../registries/778/block_sound_set.bin"),
    include_bytes!("../../../registries/778/dispense_behavior.bin"),
];

const LOGIN_FINISHED: usize = 2;
const PLAY_TRANSFER: usize = 0x84;
const CONFIGURATION_TRANSFER: usize = 0x0b;

pub(super) fn publish(phase: Phase, mut frame: Vec<u8>) -> Result<Vec<u8>> {
    let mut fields = Fields::new(&frame);
    let before = fields.int()?;
    let (ids, transfer) = match phase {
        Phase::Login => {
            if before == LOGIN_FINISHED {
                // Compression and encryption, when enabled, are negotiated in login.
                frame.push(0);
            }
            return Ok(frame);
        }
        Phase::Play => (packets::CLIENTBOUND_PLAY, PLAY_TRANSFER),
        Phase::Configuration => (packets::CLIENTBOUND_CONFIGURATION, CONFIGURATION_TRANSFER),
    };
    let after = ids.get(before).context("Unknown 26.3 clientbound packet")?;
    let mut output = Vec::with_capacity(frame.len() + 2);
    varint(usize::try_from(*after)?, &mut output);
    match (phase, before) {
        (Phase::Play, 0x32) => world::spawn(fields, &mut output, true)?,
        (Phase::Play, 0x54) => world::spawn(fields, &mut output, false)?,
        (Phase::Play, 0x23) => motion::synchronize(fields, &mut output)?,
        (Phase::Play, 0x36 | 0x37) => motion::relative(fields, &mut output)?,
        _ => output.extend_from_slice(fields.rest()),
    }
    if before == transfer {
        // Older servers have no transfer properties to include.
        varint(0, &mut output);
    }
    Ok(output)
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Option<Vec<u8>>> {
    if matches!(phase, Phase::Configuration) {
        let mut fields = Fields::new(&frame);
        if fields.int()? == 2 && fields.string(32767)? == "minecraft:mod_list" {
            return Ok(None);
        }
    }
    if matches!(phase, Phase::Play) && frame.first() == Some(&0x29) {
        let mut fields = Fields::new(&frame[1..]);
        let action = fields.int()?;
        let mut previous = vec![0x29];
        // A cancelled use becomes a release on the older backend.
        varint(action - usize::from(action >= 7), &mut previous);
        previous.extend_from_slice(fields.rest());
        return Ok(Some(previous));
    }
    Ok(Some(frame))
}
