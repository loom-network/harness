use super::{Flow, Registry, Target, item_components};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, ensure};

const MAX_SLOTS: usize = 1024;
const MAX_COMPONENTS: usize = 96;
const MAX_ITEM_DEPTH: usize = 16;

pub(super) fn window_items(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = Vec::with_capacity(payload.len());
    varint(fields.byte()?.into(), &mut output);
    varint(fields.int()?, &mut output);
    slots(&mut fields, &mut output, 0, target)?;
    slot(&mut fields, &mut output, 0, target)?;
    fields.finish()?;
    Ok(output)
}

pub(super) fn window_slot(payload: &[u8], normal_id: u8, target: Target) -> Result<(u8, Vec<u8>)> {
    let mut fields = Fields::new(payload);
    let window = fields.byte()? as i8;
    let state = fields.int()?;
    let index = fields.take(2)?;
    let mut output = Vec::with_capacity(payload.len());
    let id = match window {
        -1 => 0x59, // Set carried stack.
        -2 => {
            varint(
                usize::try_from(i16::from_be_bytes(index.try_into()?))?,
                &mut output,
            );
            0x65 // Set a slot by player inventory index.
        }
        _ => {
            varint(usize::from(window as u8), &mut output);
            varint(state, &mut output);
            output.extend_from_slice(index);
            normal_id
        }
    };
    slot(&mut fields, &mut output, 0, target)?;
    fields.finish()?;
    Ok((id, output))
}

pub(super) fn equipment(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = Vec::with_capacity(payload.len());
    varint(fields.int()?, &mut output);
    loop {
        let flags = fields.byte()?;
        output.push(flags);
        slot(&mut fields, &mut output, 0, target)?;
        if flags & 128 == 0 {
            break;
        }
    }
    fields.finish()?;
    Ok(output)
}

pub(super) fn slots(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
) -> Result<()> {
    let count = fields.int()?;
    ensure!(
        count <= MAX_SLOTS && count <= fields.rest().len(),
        "Invalid inventory size"
    );
    varint(count, output);
    for _ in 0..count {
        slot(fields, output, depth, target)?;
    }
    Ok(())
}

pub(super) fn slot(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
) -> Result<()> {
    ensure!(depth < MAX_ITEM_DEPTH, "Nested item limit exceeded");
    let count = fields.int()?;
    ensure!(count <= i32::MAX as usize, "Invalid stack count");
    varint(count, output);
    if count == 0 {
        return Ok(());
    }
    item_id(fields, output, target)?;
    let added = fields.int()?;
    let removed = fields.int()?;
    ensure!(
        added + removed <= MAX_COMPONENTS,
        "Too many item components"
    );
    let mut patch = item_components::Patch::default();
    for _ in 0..added {
        item_components::rewrite(fields, &mut patch, depth + 1, target)?;
    }
    item_components::finish(fields, patch, removed, output, target)
}

pub(super) fn item_id(fields: &mut Fields<'_>, output: &mut Vec<u8>, target: Target) -> Result<()> {
    let legacy = fields.int()?;
    let mapped = target
        .registry_id(Registry::Item, Flow::Clientbound, legacy)
        .with_context(|| format!("Unknown legacy item {legacy} for {target:?}"))?;
    varint(mapped, output);
    Ok(())
}
