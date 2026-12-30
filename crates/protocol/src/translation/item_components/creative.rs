use super::{IDS, boolean, bounded_count, component_id, mapped, nbt};
use crate::packet::{Fields, varint};
use crate::translation::{Flow, Registry, Target, inventory::MAX_COMPONENTS};
use anyhow::{Result, ensure};

const MAX_STACK_BYTES: usize = 64 * 1024;

/// Translates a creative action while leaving game mode and inventory checks to Loom.
/// A valid stack without an exact legacy representation is rejected as a whole.
pub(in crate::translation) fn rewrite(
    id: u8,
    payload: &[u8],
    target: Target,
) -> Result<Option<Vec<u8>>> {
    if payload.len() > MAX_STACK_BYTES {
        return Ok(None);
    }
    let mut fields = Fields::new(payload);
    let slot = fields.take(2)?;
    ensure!(
        matches!(i16::from_be_bytes(slot.try_into()?), -1..=45),
        "Invalid creative slot"
    );
    let mut output = vec![id];
    output.extend_from_slice(slot);
    let count = fields.int()?;
    ensure!(count <= 99, "Invalid creative stack count");
    varint(count, &mut output);
    if count > 0 && !stack(&mut fields, &mut output, target)? {
        return Ok(None);
    }
    fields.finish()?;
    Ok(Some(output))
}

fn stack(fields: &mut Fields<'_>, output: &mut Vec<u8>, target: Target) -> Result<bool> {
    let item = fields.int()?;
    let Some(legacy_item) = target.registry_id(Registry::Item, Flow::Serverbound, item) else {
        return Ok(false);
    };
    if legacy_item == 0
        || target.registry_id(Registry::Item, Flow::Clientbound, legacy_item) != Some(item)
    {
        return Ok(false);
    }
    varint(legacy_item, output);
    let added = fields.int()?;
    let removed = fields.int()?;
    ensure!(
        added <= MAX_COMPONENTS && removed <= MAX_COMPONENTS - added,
        "Too many creative stack components"
    );
    varint(added, output);
    varint(removed, output);
    let mut seen = 0_u64;
    for _ in 0..added {
        let Some(component) = read_component(fields, target, &mut seen)? else {
            return Ok(false);
        };
        varint(component, output);
        if target >= Target::Java1215 {
            let mut data = Fields::new(fields.blob(MAX_STACK_BYTES)?);
            if !component_payload(component, &mut data, output, target)? {
                return Ok(false);
            }
            data.finish()?;
        } else if !component_payload(component, fields, output, target)? {
            return Ok(false);
        }
    }
    for _ in 0..removed {
        let Some(component) = read_component(fields, target, &mut seen)? else {
            return Ok(false);
        };
        varint(component, output);
    }
    Ok(true)
}

fn read_component(
    fields: &mut Fields<'_>,
    target: Target,
    seen: &mut u64,
) -> Result<Option<usize>> {
    let modern = fields.int()?;
    for legacy in 0..IDS.len() {
        if let Some(id) = mapped(legacy, target)?
            && component_id(id, target).ok() == Some(modern)
        {
            let bit = 1_u64 << legacy;
            ensure!(*seen & bit == 0, "Duplicate creative stack component");
            *seen |= bit;
            return Ok(Some(legacy));
        }
    }
    Ok(None)
}

fn component_payload(
    component: usize,
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<bool> {
    match component {
        1..=3 | 8 | 16 | 26 | 28 => varint(fields.int()?, output),
        4 => tooltip(fields, output, target)?,
        5 | 6 => text(fields, output)?,
        7 => {
            let lines = bounded_count(fields)?;
            varint(lines, output);
            for _ in 0..lines {
                text(fields, output)?;
            }
        }
        9 | 23 => {
            let count = bounded_count(fields)?;
            varint(count, output);
            for _ in 0..count {
                varint(fields.int()?, output);
                varint(fields.int()?, output);
            }
            tooltip(fields, output, target)?;
        }
        13 if target == Target::Java1213 => varint(fields.int()?, output),
        14 | 15 | 17 => {}
        18 => output.push(boolean(fields)?),
        24 => {
            output.extend_from_slice(fields.take(4)?);
            tooltip(fields, output, target)?;
        }
        25 if target < Target::Java263 => output.extend_from_slice(fields.take(4)?),
        _ => return Ok(false),
    }
    Ok(true)
}

fn text(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let value = nbt::anonymous(fields)?;
    ensure!(
        matches!(value[0], 8..=10),
        "Invalid creative stack text component"
    );
    output.extend_from_slice(value);
    Ok(())
}

fn tooltip(fields: &mut Fields<'_>, output: &mut Vec<u8>, target: Target) -> Result<()> {
    output.push(if target < Target::Java1215 {
        boolean(fields)?
    } else {
        1
    });
    Ok(())
}

#[cfg(test)]
mod tests;
