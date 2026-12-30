use super::{Target, inventory, java1219::typed_item, nbt};
use crate::packet::{Fields, varint};
use anyhow::{Result, bail, ensure};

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
    let modern = mapped(legacy)?;
    match (legacy, modern) {
        (14, None) => patch.hidden.extend(ADDITIONAL_TOOLTIP_COMPONENTS),
        (15, None) => patch.hide_all = true,
        (_, Some(component)) => {
            patch.count += 1;
            patch.bytes.push(component);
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
) -> Result<()> {
    if patch.hide_all || !patch.hidden.is_empty() {
        patch.hidden.sort_unstable();
        patch.hidden.dedup();
        patch.count += 1;
        patch
            .bytes
            .extend([TOOLTIP_DISPLAY, u8::from(patch.hide_all)]);
        varint(patch.hidden.len(), &mut patch.bytes);
        patch.bytes.extend(patch.hidden);
    }
    let mut removed_ids = Vec::with_capacity(removed);
    for _ in 0..removed {
        removed_ids.extend(mapped(fields.int()?)?);
    }
    varint(patch.count, output);
    varint(removed_ids.len(), output);
    output.extend(patch.bytes);
    output.extend(removed_ids);
    Ok(())
}

fn mapped(legacy: usize) -> Result<Option<u8>> {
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
        37 if target == Target::Java1219 => typed_item::entity(fields, bytes)?,
        39 if target == Target::Java1219 => typed_item::block_entity(fields, bytes)?,
        0 | 5 | 6 | 19 | 27 | 36..=39 | 55 | 56 => {
            bytes.extend_from_slice(nbt::anonymous(fields)?);
        }
        1..=3 | 8 | 16 | 26 | 28 | 41 | 50 => varint(fields.int()?, bytes),
        4 => tooltip(fields, modern, &mut patch.hidden)?,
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
            tooltip(fields, modern, &mut patch.hidden)?;
        }
        13 => {
            let number = fields.int()? as u32 as i32;
            bytes.push(1);
            bytes.extend((number as f32).to_be_bytes());
            bytes.extend([0, 0, 0]);
        }
        17 => {}
        18 => bytes.push(boolean(fields)?),
        24 | 25 => {
            bytes.extend_from_slice(fields.take(4)?);
            if legacy == 24 {
                tooltip(fields, modern, &mut patch.hidden)?;
            }
        }
        29 | 30 | 52 => inventory::slots(fields, bytes, depth, target)?,
        33 | 34 => book(fields, bytes, legacy == 34)?,
        47 => profile(fields, bytes, target)?,
        48 => bytes.extend_from_slice(encoded_string(fields)?),
        51 => {
            let count = bounded_count(fields)?;
            varint(count, bytes);
            for _ in 0..count {
                inventory::item_id(fields, bytes, target)?;
            }
        }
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

fn tooltip(fields: &mut Fields<'_>, modern: u8, hidden: &mut Vec<u8>) -> Result<()> {
    if boolean(fields)? == 0 {
        hidden.push(modern);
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

fn optional_string(fields: &mut Fields<'_>, bytes: &mut Vec<u8>) -> Result<()> {
    let present = boolean(fields)?;
    bytes.push(present);
    if present == 1 {
        bytes.extend_from_slice(encoded_string(fields)?);
    }
    Ok(())
}

fn profile(fields: &mut Fields<'_>, bytes: &mut Vec<u8>, target: Target) -> Result<()> {
    if target == Target::Java1219 {
        bytes.push(0); // Partial profile preserving all supplied fields.
    }
    optional_string(fields, bytes)?;
    let uuid = boolean(fields)?;
    bytes.push(uuid);
    if uuid == 1 {
        bytes.extend_from_slice(fields.take(16)?);
    }
    let count = bounded_count(fields)?;
    varint(count, bytes);
    for _ in 0..count {
        bytes.extend_from_slice(encoded_string(fields)?);
        bytes.extend_from_slice(encoded_string(fields)?);
        optional_string(fields, bytes)?;
    }
    if target == Target::Java1219 {
        bytes.extend([0; 4]); // No skin patch overrides.
    }
    Ok(())
}

fn book(fields: &mut Fields<'_>, bytes: &mut Vec<u8>, written: bool) -> Result<()> {
    if written {
        bytes.extend_from_slice(encoded_string(fields)?);
        optional_string(fields, bytes)?;
        bytes.extend_from_slice(encoded_string(fields)?);
        varint(fields.int()?, bytes);
    }
    let count = bounded_count(fields)?;
    varint(count, bytes);
    for _ in 0..count {
        if written {
            bytes.extend_from_slice(nbt::anonymous(fields)?);
            let filtered = boolean(fields)?;
            bytes.push(filtered);
            if filtered == 1 {
                bytes.extend_from_slice(nbt::anonymous(fields)?);
            }
        } else {
            bytes.extend_from_slice(encoded_string(fields)?);
            optional_string(fields, bytes)?;
        }
    }
    if written {
        bytes.push(boolean(fields)?);
    }
    Ok(())
}
