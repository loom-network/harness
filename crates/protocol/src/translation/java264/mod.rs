pub(super) mod arguments;
mod packets;
pub(super) mod tags;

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
    output.extend_from_slice(fields.rest());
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
    Ok(Some(frame))
}
