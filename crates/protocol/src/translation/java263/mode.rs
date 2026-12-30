use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

use super::super::world;

pub(super) fn rewrite(payload: &[u8], output: &mut Vec<u8>, login: bool) -> Result<()> {
    let mut fields = Fields::new(payload);
    world::dimension(&mut fields, login)?;
    fields.take(8)?;
    output.extend_from_slice(&payload[..payload.len() - fields.rest().len()]);
    let mode = fields.byte()?;
    let previous = fields.byte()?;
    ensure!(
        mode <= 3 && (previous <= 3 || previous == 255),
        "Invalid player game mode"
    );
    varint(mode.into(), output);
    varint(
        if previous == 255 {
            0
        } else {
            usize::from(previous) + 1
        },
        output,
    );
    output.extend_from_slice(fields.rest());
    Ok(())
}
