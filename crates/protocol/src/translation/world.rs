mod light;

use super::{Target, nbt};
use crate::packet::{Fields, MAX_PACKET, varint};
use anyhow::{Result, ensure};

const HEIGHTMAPS: [&[u8]; 6] = [
    b"WORLD_SURFACE_WG",
    b"WORLD_SURFACE",
    b"OCEAN_FLOOR_WG",
    b"OCEAN_FLOOR",
    b"MOTION_BLOCKING",
    b"MOTION_BLOCKING_NO_LEAVES",
];

fn block_entity_id(legacy: usize, target: Target) -> Result<Option<usize>> {
    ensure!(legacy < 44, "Unknown 1.21.1 block entity type {legacy}");
    let modern = legacy
        + usize::from(legacy >= 10)
        + usize::from(target >= Target::Java1219 && legacy >= 39);
    Ok(target.modern_block_entity(modern))
}

pub(super) fn chunk(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = fields.take(8)?.to_vec();
    if target < Target::Java1215 {
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
    } else {
        heightmaps(&mut fields, &mut output)?;
    }
    let sections = target.chunk_sections(fields.blob(MAX_PACKET)?)?;
    varint(sections.len(), &mut output);
    output.extend(sections);
    let entities = fields.int()?;
    ensure!(
        entities <= fields.rest().len() / 5,
        "Invalid chunk block entity count"
    );
    let mut translated = Vec::new();
    let mut translated_count = 0;
    for _ in 0..entities {
        let position = fields.take(3)?;
        let id = block_entity_id(fields.int()?, target)?;
        let data = nbt::anonymous(&mut fields)?;
        if let Some(id) = id {
            translated_count += 1;
            translated.extend_from_slice(position);
            varint(id, &mut translated);
            translated.extend_from_slice(data);
        }
    }
    varint(translated_count, &mut output);
    output.extend(translated);
    if target >= Target::Java263 {
        light::write(&mut fields, &mut output)?;
    } else {
        output.extend_from_slice(fields.rest());
    }
    Ok(output)
}

pub(super) fn light_update(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    // Keep the original VarInt bytes, including negative chunk coordinates.
    fields.int()?;
    fields.int()?;
    let mut output = payload[..payload.len() - fields.rest().len()].to_vec();
    light::write(&mut fields, &mut output)?;
    Ok(output)
}

pub(super) fn block_entity(
    payload: &[u8],
    target: Target,
    packet_id: u8,
) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let position = fields.take(8)?;
    let id = block_entity_id(fields.int()?, target)?;
    let data = nbt::anonymous(&mut fields)?;
    fields.finish()?;
    Ok(id.map(|id| {
        let mut output = Vec::with_capacity(payload.len() + 2);
        varint(packet_id.into(), &mut output);
        output.extend_from_slice(position);
        varint(id, &mut output);
        output.extend_from_slice(data);
        output
    }))
}

fn heightmaps(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let mut entries = [None; HEIGHTMAPS.len()];
    ensure!(fields.byte()? == 10, "Expected a chunk heightmap compound");
    loop {
        let tag = fields.byte()?;
        if tag == 0 {
            break;
        }
        ensure!(tag == 12, "Expected a heightmap long array");
        let name = nbt::name(fields)?;
        let data = nbt::array(fields, 8)?;
        if let Some(index) = HEIGHTMAPS.iter().position(|&known| known == name) {
            ensure!(
                entries[index].replace(data).is_none(),
                "Duplicate heightmap"
            );
        }
    }
    varint(entries.iter().flatten().count(), output);
    for (kind, values) in entries.into_iter().enumerate() {
        if let Some(data) = values {
            varint(kind, output);
            varint(data.len() / 8, output);
            output.extend_from_slice(data);
        }
    }
    Ok(())
}

pub(super) fn dimension<'a>(fields: &mut Fields<'a>, login: bool) -> Result<&'a str> {
    if login {
        fields.take(5)?;
        let worlds = fields.int()?;
        ensure!(worlds <= fields.rest().len(), "Invalid world count");
        for _ in 0..worlds {
            fields.string(32767)?;
        }
        for _ in 0..3 {
            fields.int()?;
        }
        fields.take(3)?;
    }
    fields.int()?;
    fields.string(32767)
}

pub(super) fn spawn(payload: &[u8], login: bool) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let dimension = dimension(&mut fields, login)?;
    fields.take(12)?;
    match fields.byte()? {
        0 => {}
        1 => {
            fields.string(32767)?;
            fields.take(8)?;
        }
        _ => anyhow::bail!("Invalid last death location flag"),
    }
    fields.int()?;
    let flags = fields.rest();
    ensure!(flags.len() == 1, "Invalid world entry flags");
    let sea_level = match dimension {
        "minecraft:the_nether" => 32,
        "minecraft:the_end" => 0,
        _ => 63,
    };
    let mut output = payload[..payload.len() - flags.len()].to_vec();
    varint(sea_level, &mut output);
    output.extend_from_slice(flags);
    Ok(output)
}

pub(super) fn position(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let coordinates = fields.take(24)?;
    let rotation = fields.take(8)?;
    let flags = fields.byte()?;
    ensure!(flags & !0x1f == 0, "Invalid relative teleport flags");
    let teleport_id = fields.int()?;
    fields.finish()?;
    let mut output = Vec::with_capacity(payload.len() + 27);
    varint(teleport_id, &mut output);
    output.extend_from_slice(coordinates);
    output.extend_from_slice(&[0; 24]);
    output.extend_from_slice(rotation);
    // Relative axes preserve the corresponding velocity on the older client.
    let relative_velocity = u32::from(flags & 7) << 5;
    output.extend_from_slice(&(u32::from(flags) | relative_velocity).to_be_bytes());
    Ok(output)
}
