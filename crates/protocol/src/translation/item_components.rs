pub(super) mod creative;
mod decorations;
mod text;

use super::{Target, inventory, java261, java1219::typed_item, java12111, nbt};
use crate::packet::{Fields, string, varint};
use anyhow::{Context, Result, bail, ensure};

// Packet component identifiers in Java 1.21.1 order, with their 1.21.6 equivalents.
const IDS: [Option<u8>; 57] = [
    Some(0),
    Some(1),
    Some(2),
    Some(3),
    Some(4),
    Some(5),
    Some(6),
    Some(8),
    Some(9),
    Some(10),
    Some(11),
    Some(12),
    Some(13),
    Some(14),
    None,
    None,
    Some(16),
    Some(17),
    Some(18),
    Some(19),
    Some(20),
    Some(24),
    Some(25),
    Some(34),
    Some(35),
    Some(36),
    Some(37),
    Some(38),
    Some(39),
    Some(40),
    Some(41),
    Some(42),
    Some(44),
    Some(45),
    Some(46),
    Some(47),
    Some(48),
    Some(49),
    Some(50),
    Some(51),
    Some(52),
    Some(54),
    Some(55),
    Some(57),
    Some(58),
    Some(59),
    Some(60),
    Some(61),
    Some(62),
    Some(63),
    Some(64),
    Some(65),
    Some(66),
    Some(67),
    Some(68),
    Some(69),
    Some(70),
];
const TOOLTIP_DISPLAY: u8 = 15;
const ADDITIONAL_TOOLTIP_COMPONENTS: [u8; 10] = [40, 41, 42, 45, 46, 52, 55, 63, 66, 68];

#[derive(Default)]
pub(super) struct Patch {
    count: usize,
    bytes: Vec<u8>,
    hide_all: bool,
    hidden: Vec<u8>,
}

pub(super) fn rewrite(
    fields: &mut Fields<'_>,
    patch: &mut Patch,
    depth: usize,
    target: Target,
) -> Result<()> {
    let legacy = fields.int()?;
    let modern = mapped(legacy, target)?;
    match (legacy, modern) {
        (14, None) => patch.hidden.extend(ADDITIONAL_TOOLTIP_COMPONENTS),
        (15, None) => patch.hide_all = true,
        (25, _) if target >= Target::Java263 => {
            fields.take(4)?;
        }
        (_, Some(component)) => {
            patch.count += 1;
            varint(component_id(component, target)?, &mut patch.bytes);
            payload(legacy, component, fields, patch, depth, target)?;
        }
        _ => bail!("No equivalent for item component {legacy}"),
    }
    Ok(())
}

pub(super) fn finish(
    fields: &mut Fields<'_>,
    mut patch: Patch,
    removed: usize,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    if patch.hide_all || !patch.hidden.is_empty() {
        patch.hidden.sort_unstable();
        patch.hidden.dedup();
        patch.count += 1;
        varint(component_id(TOOLTIP_DISPLAY, target)?, &mut patch.bytes);
        if target >= Target::Java264 {
            patch.bytes.push(1); // Enable vanilla tooltip line wrapping.
        }
        patch.bytes.push(u8::from(patch.hide_all));
        varint(patch.hidden.len(), &mut patch.bytes);
        for id in patch.hidden {
            varint(component_id(id, target)?, &mut patch.bytes);
        }
    }
    let mut removed_ids = Vec::with_capacity(removed);
    for _ in 0..removed {
        let legacy = fields.int()?;
        if let Some(id) = mapped(legacy, target)?
            && (legacy != 25 || target < Target::Java263)
        {
            removed_ids.push(component_id(id, target)?);
        }
    }
    varint(patch.count, output);
    varint(removed_ids.len(), output);
    output.extend(patch.bytes);
    for id in removed_ids {
        varint(id, output);
    }
    Ok(())
}

fn component_id(id: u8, target: Target) -> Result<usize> {
    let id = if target >= Target::Java12111 {
        java12111::component_id(id)
    } else {
        id
    };
    let id = if target >= Target::Java261 {
        java261::component_id(id)
    } else {
        id
    };
    target
        .modern_component(id.into())
        .context("Unknown item data component")
}

fn mapped(legacy: usize, target: Target) -> Result<Option<u8>> {
    if target < Target::Java1215 {
        return target
            .legacy_component(legacy)
            .map(u8::try_from)
            .transpose()
            .map_err(Into::into);
    }
    IDS.get(legacy)
        .copied()
        .ok_or_else(|| anyhow::anyhow!("Unknown 1.21.1 item component {legacy}"))
}

fn payload(
    legacy: usize,
    modern: u8,
    fields: &mut Fields<'_>,
    patch: &mut Patch,
    depth: usize,
    target: Target,
) -> Result<()> {
    let bytes = &mut patch.bytes;
    match legacy {
        37 if target >= Target::Java1219 => typed_item::entity(fields, bytes, target)?,
        39 if target >= Target::Java1219 => typed_item::block_entity(fields, bytes)?,
        0 | 5 | 6 | 19 | 27 | 36..=39 | 55 | 56 => {
            bytes.extend_from_slice(nbt::anonymous(fields)?);
        }
        1..=3 | 8 | 16 | 26 | 28 | 41 | 50 => varint(fields.int()?, bytes),
        4 => tooltip(fields, modern, patch, target)?,
        7 => {
            let count = bounded_count(fields)?;
            varint(count, bytes);
            for _ in 0..count {
                let line = nbt::anonymous(fields)?;
                if line == [0] {
                    bytes.extend([8, 0, 0]);
                } else {
                    bytes.extend_from_slice(line);
                }
            }
        }
        9 | 23 => {
            let count = bounded_count(fields)?;
            varint(count, bytes);
            for _ in 0..count {
                varint(fields.int()?, bytes);
                varint(fields.int()?, bytes);
            }
            tooltip(fields, modern, patch, target)?;
        }
        13 if target == Target::Java1213 => varint(fields.int()?, bytes),
        13 => {
            let number = fields.int()? as u32 as i32;
            bytes.push(1);
            bytes.extend((number as f32).to_be_bytes());
            bytes.extend([0, 0, 0]);
        }
        14 | 15 | 17 => {}
        18 => bytes.push(boolean(fields)?),
        21 => string("minecraft:is_fire", bytes),
        24 | 25 => {
            bytes.extend_from_slice(fields.take(4)?);
            if legacy == 24 {
                tooltip(fields, modern, patch, target)?;
            }
        }
        29 | 30 | 52 => inventory::nested_slots(fields, bytes, depth, target, legacy == 52)?,
        33 | 34 => text::book(fields, bytes, legacy == 34)?,
        47 => text::profile(fields, bytes, target)?,
        48 => bytes.extend_from_slice(encoded_string(fields)?),
        49 => decorations::banner(fields, bytes)?,
        51 => decorations::pot(fields, bytes, target)?,
        53 => {
            let count = bounded_count(fields)?;
            varint(count, bytes);
            for _ in 0..count {
                bytes.extend_from_slice(encoded_string(fields)?);
                bytes.extend_from_slice(encoded_string(fields)?);
            }
        }
        _ => bail!("Missing conversion for 1.21.1 item component {legacy}"),
    }
    Ok(())
}

fn boolean(fields: &mut Fields<'_>) -> Result<u8> {
    let value = fields.byte()?;
    ensure!(value <= 1, "Invalid component flag");
    Ok(value)
}

fn tooltip(fields: &mut Fields<'_>, modern: u8, patch: &mut Patch, target: Target) -> Result<()> {
    let visible = boolean(fields)?;
    if target < Target::Java1215 {
        patch.bytes.push(visible);
    } else if visible == 0 {
        patch.hidden.push(modern);
    }
    Ok(())
}

fn bounded_count(fields: &mut Fields<'_>) -> Result<usize> {
    let count = fields.int()?;
    ensure!(
        count <= 1024 && count <= fields.rest().len(),
        "Invalid component list size"
    );
    Ok(count)
}

fn encoded_string<'a>(fields: &mut Fields<'a>) -> Result<&'a [u8]> {
    let start = fields.rest();
    fields.string(32767)?;
    Ok(&start[..start.len() - fields.rest().len()])
}

#[test]
fn tooltip_visibility_uses_the_target_layout() -> Result<()> {
    for target in [Target::Java263, Target::Java264, Target::Java2641] {
        let patch = Patch {
            hide_all: true,
            hidden: vec![10],
            ..Patch::default()
        };
        let mut output = Vec::new();
        finish(&mut Fields::new(&[]), patch, 0, &mut output, target)?;
        let mut fields = Fields::new(&output);
        assert_eq!(fields.take(2)?, [1, 0]);
        assert_eq!(fields.int()?, component_id(TOOLTIP_DISPLAY, target)?);
        if target >= Target::Java264 {
            assert_eq!(fields.byte()?, 1);
        }
        assert_eq!(fields.take(2)?, [1, 1]);
        assert_eq!(fields.int()?, component_id(10, target)?);
        fields.finish()?;
    }
    Ok(())
}
