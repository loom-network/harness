use super::{Flow, Registry, Target, item_components};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, ensure};

const MAX_SLOTS: usize = 1024;
pub(super) const MAX_COMPONENTS: usize = 96;
const MAX_ITEM_DEPTH: usize = 16;

#[derive(Clone, Copy)]
enum StackEncoding {
    Slot,
    Template,
    OptionalTemplate,
}

pub(super) fn window_items(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = Vec::with_capacity(payload.len());
    varint(fields.byte()?.into(), &mut output);
    varint(fields.int()?, &mut output);
    slots(&mut fields, &mut output, 0, target, StackEncoding::Slot)?;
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

pub(super) fn nested_slots(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
    container: bool,
) -> Result<()> {
    let encoding = match (target >= Target::Java261, container) {
        (false, _) => StackEncoding::Slot,
        (true, false) => StackEncoding::Template,
        (true, true) => StackEncoding::OptionalTemplate,
    };
    slots(fields, output, depth, target, encoding)
}

fn slots(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
    encoding: StackEncoding,
) -> Result<()> {
    let count = fields.int()?;
    ensure!(
        count <= MAX_SLOTS && count <= fields.rest().len(),
        "Invalid inventory size"
    );
    varint(count, output);
    for _ in 0..count {
        stack(fields, output, depth, target, encoding)?;
    }
    Ok(())
}

pub(super) fn slot(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
) -> Result<()> {
    stack(fields, output, depth, target, StackEncoding::Slot)
}

pub(super) fn template(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    stack(fields, output, 0, target, StackEncoding::Template)
}

fn stack(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    depth: usize,
    target: Target,
    encoding: StackEncoding,
) -> Result<()> {
    ensure!(depth < MAX_ITEM_DEPTH, "Nested item limit exceeded");
    let count = fields.int()?;
    ensure!(count <= i32::MAX as usize, "Invalid stack count");
    match encoding {
        StackEncoding::Slot => {
            varint(count, output);
            if count == 0 {
                return Ok(());
            }
            item_id(fields, output, target)?;
        }
        StackEncoding::Template | StackEncoding::OptionalTemplate => {
            if matches!(encoding, StackEncoding::OptionalTemplate) {
                output.push(u8::from(count != 0));
                if count == 0 {
                    return Ok(());
                }
            }
            ensure!(count > 0, "Expected a nonempty item template");
            item_id(fields, output, target)?;
            varint(count, output);
        }
    }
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

#[test]
fn translates_empty_and_occupied_nested_container_slots_to_templates() -> Result<()> {
    let mut fields = Fields::new(&[2, 0, 1, 1, 0, 0]);
    let mut output = Vec::new();
    nested_slots(&mut fields, &mut output, 1, Target::Java261, true)?;
    assert_eq!(output, [2, 0, 1, 1, 1, 0, 0]);
    fields.finish()
}
