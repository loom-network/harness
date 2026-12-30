mod append;
mod jukebox;
mod wolf;

use super::{Target, java261, java263, java264, java12111, nbt, registry_nbt};
use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};
use std::sync::OnceLock;

pub fn supplemental_registries(target: Target) -> impl Iterator<Item = &'static Vec<u8>> {
    static COMMON: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    static VARIANTS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let common = COMMON.get_or_init(|| vec![instruments(), registry("minecraft:dialog", 0)]);
    let variants = if target >= Target::Java261 || target < Target::Java1215 {
        &[][..]
    } else {
        VARIANTS.get_or_init(|| {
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
            ]
        })
    };
    let supported = if target >= Target::Java1216 {
        common.as_slice()
    } else {
        &common[..1]
    };
    variants.iter().chain(supported)
}

impl Target {
    pub fn additional_registries(self) -> impl Iterator<Item = &'static [u8]> {
        let modern = if self >= Self::Java12111 {
            java12111::REGISTRIES
        } else {
            &[]
        };
        let specific = match self {
            Self::Java12111 => java12111::TIMELINE,
            Self::Java261 | Self::Java262 | Self::Java263 | Self::Java264 | Self::Java2641 => {
                java261::REGISTRIES
            }
            _ => &[],
        };
        let later = if self >= Self::Java263 {
            java263::registry::ADDITIONAL
        } else {
            &[]
        };
        let latest = if self >= Self::Java264 {
            java264::REGISTRIES
        } else {
            &[]
        };
        modern
            .iter()
            .chain(specific)
            .chain(later)
            .chain(latest)
            .copied()
    }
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

pub(super) fn rewrite(payload: &[u8], target: Target) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let name = fields.string(32767)?;
    if name == "minecraft:damage_type" {
        return damage_types(fields, target);
    }
    if name == "minecraft:trim_material" && target >= Target::Java261 {
        return append::required(
            payload,
            include_bytes!("../../registries/775/trim_material.bin"),
        );
    }
    if name == "minecraft:jukebox_song" && target >= Target::Java261 {
        return jukebox::fill_missing(payload, target);
    }
    let entry = match name {
        "minecraft:wolf_variant" if target >= Target::Java261 => wolf::with_baby_assets,
        "minecraft:wolf_variant" if target >= Target::Java1215 => wolf::with_adult_assets,
        "minecraft:worldgen/biome" if target >= Target::Java12111 => java12111::environment::biome,
        "minecraft:dimension_type" if target >= Target::Java261 => {
            java12111::environment::dimension_with_clock
        }
        "minecraft:dimension_type" if target >= Target::Java12111 => {
            java12111::environment::dimension
        }
        "minecraft:worldgen/biome" if target >= Target::Java1214 => registry_nbt::biome,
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

fn damage_types(mut fields: Fields<'_>, target: Target) -> Result<Option<Vec<u8>>> {
    let count = fields.int()?;
    let entries = fields.rest();
    ensure!(count <= entries.len() / 2, "Invalid damage type count");
    let additions = [
        "minecraft:ender_pearl",
        "minecraft:mace_smash",
        "minecraft:spear",
    ];
    let additions = &additions[..2 + usize::from(target >= Target::Java12111)];
    let mut missing = [true; 3];
    for _ in 0..count {
        let key = fields.string(32767)?;
        if let Some(index) = additions.iter().position(|&addition| addition == key) {
            missing[index] = false;
        }
        match fields.byte()? {
            0 => {}
            1 => {
                nbt::anonymous(&mut fields)?;
            }
            _ => anyhow::bail!("Invalid damage type presence flag"),
        }
    }
    fields.finish()?;
    let extra = missing[..additions.len()]
        .iter()
        .filter(|&&missing| missing)
        .count();
    if extra == 0 {
        return Ok(None);
    }
    let mut output = Vec::with_capacity(entries.len() + 256);
    string("minecraft:damage_type", &mut output);
    varint(count + extra, &mut output);
    output.extend_from_slice(entries);
    for (index, &key) in additions.iter().enumerate() {
        if !missing[index] {
            continue;
        }
        entry(key, &mut output);
        tagged_string("scaling", "when_caused_by_living_non_player", &mut output);
        if index == 0 {
            tagged_string("death_message_type", "fall_variants", &mut output);
            tagged_string("message_id", "fall", &mut output);
            tagged_float("exhaustion", 0.0, &mut output);
        } else {
            tagged_string(
                "message_id",
                key.strip_prefix("minecraft:").unwrap_or(key),
                &mut output,
            );
            tagged_float("exhaustion", 0.1, &mut output);
        }
        output.push(0);
    }
    Ok(Some(output))
}
