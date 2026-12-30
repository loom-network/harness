use super::{nbt, registry_nbt};
use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};
use std::sync::OnceLock;

pub fn supplemental_registries() -> &'static [Vec<u8>] {
    static REGISTRIES: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    REGISTRIES.get_or_init(|| {
        vec![
            variants("frog", &["temperate", "warm", "cold"]),
            variants(
                "cat",
                &[
                    "tabby",
                    "black",
                    "red",
                    "siamese",
                    "british_shorthair",
                    "calico",
                    "persian",
                    "ragdoll",
                    "white",
                    "jellie",
                    "all_black",
                ],
            ),
            variants("pig", &["temperate"]),
            variants("cow", &["temperate"]),
            variants("chicken", &["temperate"]),
            wolf_sounds(),
            instruments(),
            registry("minecraft:dialog", 0),
        ]
    })
}

fn registry(name: &str, count: usize) -> Vec<u8> {
    let mut packet = vec![7];
    string(name, &mut packet);
    varint(count, &mut packet);
    packet
}

fn variants(entity: &str, keys: &[&str]) -> Vec<u8> {
    let mut packet = registry(&format!("minecraft:{entity}_variant"), keys.len());
    for key in keys {
        let asset = if entity == "cat" {
            format!("minecraft:entity/cat/{key}")
        } else {
            format!("minecraft:entity/{entity}/{key}_{entity}")
        };
        entry(&format!("minecraft:{key}"), &mut packet);
        tagged_string("asset_id", &asset, &mut packet);
        packet.push(0);
    }
    packet
}

fn wolf_sounds() -> Vec<u8> {
    let mut packet = registry("minecraft:wolf_sound_variant", 1);
    entry("minecraft:classic", &mut packet);
    for sound in ["ambient", "death", "growl", "hurt", "pant", "whine"] {
        tagged_string(
            &format!("{sound}_sound"),
            &format!("minecraft:entity.wolf.{sound}"),
            &mut packet,
        );
    }
    packet.push(0);
    packet
}

fn instruments() -> Vec<u8> {
    let keys = [
        "ponder", "sing", "seek", "feel", "admire", "call", "yearn", "dream",
    ];
    let mut packet = registry("minecraft:instrument", keys.len());
    for (index, key) in keys.into_iter().enumerate() {
        entry(&format!("minecraft:{key}_goat_horn"), &mut packet);
        tagged_string(
            "sound_event",
            &format!("minecraft:item.goat_horn.sound.{index}"),
            &mut packet,
        );
        tagged_float("range", 256.0, &mut packet);
        tagged_float("use_duration", 7.0, &mut packet);
        packet.push(10);
        utf("description", &mut packet);
        tagged_string(
            "translate",
            &format!("instrument.minecraft.{key}_goat_horn"),
            &mut packet,
        );
        packet.extend([0, 0]);
    }
    packet
}

fn entry(key: &str, packet: &mut Vec<u8>) {
    string(key, packet);
    packet.extend([1, 10]);
}

fn tagged_string(name: &str, value: &str, packet: &mut Vec<u8>) {
    packet.push(8);
    utf(name, packet);
    utf(value, packet);
}

fn tagged_float(name: &str, value: f32, packet: &mut Vec<u8>) {
    packet.push(5);
    utf(name, packet);
    packet.extend(value.to_be_bytes());
}

pub(super) fn utf(value: &str, packet: &mut Vec<u8>) {
    // Only registry keys, texture IDs and translation keys generated above are used here.
    packet.extend((value.len() as u16).to_be_bytes());
    packet.extend(value.as_bytes());
}

pub(super) fn rewrite(payload: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let name = fields.string(32767)?;
    let entry = match name {
        "minecraft:wolf_variant" => wolf_assets,
        "minecraft:worldgen/biome" => registry_nbt::biome,
        "minecraft:enchantment" => registry_nbt::enchantment,
        _ => return Ok(None),
    };
    let count = fields.int()?;
    ensure!(
        count <= fields.rest().len() / 2,
        "Invalid registry entry count"
    );
    let mut output = Vec::with_capacity(payload.len());
    string(name, &mut output);
    varint(count, &mut output);
    for _ in 0..count {
        let key = fields.string(32767)?;
        string(key, &mut output);
        let present = fields.byte()?;
        ensure!(present <= 1, "Invalid registry entry flag");
        output.push(present);
        if present == 1 {
            entry(&mut fields, &mut output)?;
        }
    }
    fields.finish()?;
    Ok(Some(output))
}

fn wolf_assets(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    ensure!(fields.byte()? == 10, "Expected a wolf variant compound");
    output.push(10);
    let mut assets = [None; 3];
    loop {
        let input = fields.rest();
        let tag = fields.byte()?;
        if tag == 0 {
            break;
        }
        let name = nbt::name(fields)?;
        let value = nbt::child(fields, tag)?;
        let asset_index = match name {
            b"wild_texture" => 0,
            b"tame_texture" => 1,
            b"angry_texture" => 2,
            b"biomes" => continue,
            _ => {
                output.extend_from_slice(&input[..input.len() - fields.rest().len()]);
                continue;
            }
        };
        ensure!(tag == 8, "Expected a wolf texture ID");
        assets[asset_index] = Some(value);
    }
    output.push(10);
    utf("assets", output);
    for (name, asset) in ["wild", "tame", "angry"].into_iter().zip(assets) {
        let asset = asset.ok_or_else(|| anyhow::anyhow!("Missing wolf texture {name}"))?;
        output.push(8);
        utf(name, output);
        output.extend_from_slice(asset);
    }
    output.extend([0, 0]);
    Ok(())
}
