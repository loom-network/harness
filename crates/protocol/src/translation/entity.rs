use super::Target;
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail, ensure};

pub(super) fn attributes(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let entity = fields.int()?;
    let count = fields.int()?;
    ensure!(count <= fields.rest().len() / 10, "Invalid attribute count");
    let mut output = Vec::with_capacity(payload.len());
    varint(entity, &mut output);
    varint(count, &mut output);
    for _ in 0..count {
        let attribute = match fields.int()? {
            id @ 0..=7 => id,
            id @ 8..=29 => id + 1,
            30 => 32,
            id => bail!("Unknown 1.21.1 attribute {id}"),
        };
        let attribute = target
            .modern_attribute(attribute)
            .context("Unknown attribute")?;
        varint(attribute, &mut output);
        output.extend_from_slice(fields.take(8)?);
        let modifiers = fields.int()?;
        ensure!(
            modifiers <= fields.rest().len() / 10,
            "Invalid attribute modifier count"
        );
        varint(modifiers, &mut output);
        let start = fields.rest();
        for _ in 0..modifiers {
            fields.string(32767)?;
            fields.take(9)?;
        }
        // Modifier identifiers, amounts and operations have the same wire layouts.
        output.extend_from_slice(&start[..start.len() - fields.rest().len()]);
    }
    fields.finish()?;
    Ok(output)
}
