use crate::packet::{Fields, varint};
use anyhow::{Context, Result};

use super::packets;

const ACCEPT_TELEPORTATION: usize = 0;
const PLAYER_ACTION: usize = 0x29;
const PUNCH: usize = 0x2e;

pub(super) fn read(frame: Vec<u8>) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(&frame);
    let id = fields.int()?;
    let previous = packets::SERVERBOUND_PLAY
        .get(id)
        .context("Unknown 26.3 gameplay packet")?;
    let mut output = Vec::with_capacity(frame.len());
    varint(usize::try_from(*previous)?, &mut output);
    match id {
        ACCEPT_TELEPORTATION => {
            varint(fields.int()?, &mut output);
            fields.take(32)?;
            fields.finish()?;
        }
        PLAYER_ACTION => {
            let action = fields.int()?;
            if action == 1 {
                // Older backends only use the original face for this block break.
                return Ok(None);
            }
            varint(action - usize::from(action > 1), &mut output);
            output.extend_from_slice(fields.rest());
        }
        PUNCH => {
            fields.finish()?;
            varint(0, &mut output);
        }
        _ => output.extend_from_slice(fields.rest()),
    }
    Ok(Some(output))
}
