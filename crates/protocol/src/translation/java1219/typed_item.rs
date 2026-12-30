use crate::packet::{Fields, varint};
use crate::translation::{Target, nbt};
use anyhow::{Context, Result, ensure};

// Protocol 773 block entity registry order, checked against ViaVersion's 1.21.9 identifiers.
const BLOCK_ENTITY_TYPES: [&str; 49] = [
    "furnace",
    "chest",
    "trapped_chest",
    "ender_chest",
    "jukebox",
    "dispenser",
    "dropper",
    "sign",
    "hanging_sign",
    "mob_spawner",
    "creaking_heart",
    "piston",
    "brewing_stand",
    "enchanting_table",
    "end_portal",
    "beacon",
    "skull",
    "daylight_detector",
    "hopper",
    "comparator",
    "banner",
    "structure_block",
    "end_gateway",
    "command_block",
    "shulker_box",
    "bed",
    "conduit",
    "barrel",
    "smoker",
    "blast_furnace",
    "lectern",
    "bell",
    "jigsaw",
    "campfire",
    "beehive",
    "sculk_sensor",
    "calibrated_sculk_sensor",
    "sculk_catalyst",
    "sculk_shrieker",
    "chiseled_bookshelf",
    "shelf",
    "brushable_block",
    "decorated_pot",
    "crafter",
    "trial_spawner",
    "vault",
    "test_block",
    "test_instance_block",
    "copper_golem_statue",
];

pub(in crate::translation) fn entity(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    let tag = nbt::anonymous(fields)?;
    let name = identifier(tag)?.unwrap_or("minecraft:pig");
    let legacy = crate::registry::entity(name)?;
    let id = target
        .clientbound_entity(legacy)
        .context("Missing entity component type")?;
    varint(id, output);
    output.extend_from_slice(tag);
    Ok(())
}

pub(in crate::translation) fn block_entity(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<()> {
    let tag = nbt::anonymous(fields)?;
    let name = identifier(tag)?.unwrap_or("furnace");
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = BLOCK_ENTITY_TYPES
        .iter()
        .position(|&key| key == name)
        .context("Unknown block entity component type")?;
    varint(id, output);
    output.extend_from_slice(tag);
    Ok(())
}

fn identifier(tag: &[u8]) -> Result<Option<&str>> {
    let mut fields = Fields::new(tag);
    ensure!(fields.byte()? == 10, "Expected item component compound");
    loop {
        let item = fields.byte()?;
        if item == 0 {
            return Ok(None);
        }
        if nbt::name(&mut fields)? == b"id" && item == 8 {
            return Ok(Some(std::str::from_utf8(nbt::name(&mut fields)?)?));
        }
        nbt::child(&mut fields, item)?;
    }
}

#[test]
fn separates_the_block_entity_registry_id_from_item_nbt() -> Result<()> {
    let mut tag = vec![10, 8, 0, 2, b'i', b'd', 0, 5];
    tag.extend(b"chest");
    tag.push(0);
    let mut fields = Fields::new(&tag);
    let mut output = Vec::new();
    block_entity(&mut fields, &mut output)?;
    assert_eq!(output[0], 1);
    assert_eq!(output[1..], tag);
    fields.finish()
}
