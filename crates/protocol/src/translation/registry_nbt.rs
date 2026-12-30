use super::{nbt, registry_packets::utf};
use crate::packet::Fields;
use anyhow::{Result, ensure};

type FieldRewriter = fn(&[u8], u8, usize, &mut Fields<'_>, &mut Vec<u8>) -> Result<bool>;

pub(super) fn biome(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    rewrite(fields, output, biome_field)
}

pub(super) fn enchantment(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    rewrite(fields, output, enchantment_field)
}

fn rewrite(fields: &mut Fields<'_>, output: &mut Vec<u8>, field: FieldRewriter) -> Result<()> {
    ensure!(fields.byte()? == 10, "Expected registry entry compound");
    output.push(10);
    payload(fields, output, 10, 0, field)
}

fn payload(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    tag: u8,
    depth: usize,
    field: FieldRewriter,
) -> Result<()> {
    ensure!(depth < 64, "NBT nesting limit exceeded");
    match tag {
        10 => loop {
            let input = fields.rest();
            let child = fields.byte()?;
            if child == 0 {
                output.push(0);
                break;
            }
            let name = nbt::name(fields)?;
            let prefix = &input[..input.len() - fields.rest().len()];
            if !field(name, child, depth, fields, output)? {
                output.extend_from_slice(prefix);
                payload(fields, output, child, depth + 1, field)?;
            }
        },
        9 => {
            let child = fields.byte()?;
            let count = nbt::length(fields)?;
            ensure!(count <= fields.rest().len(), "Invalid NBT list length");
            output.push(child);
            output.extend((count as u32).to_be_bytes());
            for _ in 0..count {
                payload(fields, output, child, depth + 1, field)?;
            }
        }
        _ => output.extend_from_slice(nbt::child(fields, tag)?),
    }
    Ok(())
}

fn biome_field(
    name: &[u8],
    tag: u8,
    depth: usize,
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<bool> {
    if name != b"music" || tag != 10 || depth != 1 {
        return Ok(false);
    }
    output.push(9);
    utf("music", output);
    output.extend([10, 0, 0, 0, 1, 10]);
    utf("data", output);
    output.extend_from_slice(nbt::child(fields, 10)?);
    output.push(3);
    utf("weight", output);
    output.extend([0, 0, 0, 1, 0]);
    Ok(true)
}

fn enchantment_field(
    name: &[u8],
    tag: u8,
    _depth: usize,
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<bool> {
    let field = match (tag, name) {
        (8, b"attribute") => "attribute",
        (8, b"type") => "type",
        _ => return Ok(false),
    };
    let value = nbt::name(fields)?;
    output.push(8);
    utf(field, output);
    let value = match field {
        "type" if value == b"minecraft:damage_item" => b"minecraft:change_item_damage",
        "attribute" => {
            let attribute = value
                .strip_prefix(b"minecraft:generic.")
                .or_else(|| value.strip_prefix(b"minecraft:player."))
                .or_else(|| value.strip_prefix(b"minecraft:zombie."));
            if let Some(attribute) = attribute {
                output.extend(((b"minecraft:".len() + attribute.len()) as u16).to_be_bytes());
                output.extend(b"minecraft:");
                output.extend(attribute);
                return Ok(true);
            }
            value
        }
        _ => value,
    };
    output.extend((value.len() as u16).to_be_bytes());
    output.extend(value);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(field: &str, value: &str, data: &mut Vec<u8>) {
        data.push(8);
        utf(field, data);
        utf(value, data);
    }

    fn compound(field: &str, data: &mut Vec<u8>) {
        data.push(10);
        utf(field, data);
    }

    #[test]
    fn wraps_biome_music_in_a_single_weighted_entry() {
        let mut input = vec![10];
        compound("effects", &mut input);
        compound("music", &mut input);
        string("sound", "example:forest", &mut input);
        input.extend([0, 0, 0]);

        let mut expected = vec![10];
        compound("effects", &mut expected);
        expected.push(9);
        utf("music", &mut expected);
        expected.extend([10, 0, 0, 0, 1]);
        compound("data", &mut expected);
        string("sound", "example:forest", &mut expected);
        expected.extend([0, 3]);
        utf("weight", &mut expected);
        expected.extend([0, 0, 0, 1, 0, 0, 0]);

        let mut output = Vec::new();
        biome(&mut Fields::new(&input), &mut output).unwrap();
        assert_eq!(output, expected);
    }

    #[test]
    fn migrates_named_enchantment_effects_inside_lists() {
        let effects = |effect, attribute| {
            let mut bytes = vec![10, 9];
            utf("effects", &mut bytes);
            bytes.extend([10, 0, 0, 0, 1]);
            string("type", effect, &mut bytes);
            string("attribute", attribute, &mut bytes);
            string("description", "minecraft:damage_item", &mut bytes);
            bytes.extend([0, 0]);
            bytes
        };
        let input = effects("minecraft:damage_item", "minecraft:generic.movement_speed");
        let mut output = Vec::new();
        enchantment(&mut Fields::new(&input), &mut output).unwrap();
        assert_eq!(
            output,
            effects("minecraft:change_item_damage", "minecraft:movement_speed")
        );
    }
}
