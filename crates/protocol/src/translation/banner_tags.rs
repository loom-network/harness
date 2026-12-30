use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};

use super::nbt;

const REGISTRY: &str = "minecraft:banner_pattern";
const PATTERNS: [(&str, &str); 2] = [
    ("minecraft:pattern_item/field_masoned", "minecraft:bricks"),
    (
        "minecraft:pattern_item/bordure_indented",
        "minecraft:curly_border",
    ),
];

#[derive(Default)]
pub(super) struct BannerTags([Option<usize>; PATTERNS.len()]);

impl BannerTags {
    pub(super) fn register(&mut self, mut fields: Fields<'_>) -> Result<()> {
        if fields.string(32767)? != REGISTRY {
            return Ok(());
        }
        let count = fields.int()?;
        ensure!(
            count <= fields.rest().len() / 2,
            "Invalid banner registry entry count"
        );
        self.0 = [None; PATTERNS.len()];
        for id in 0..count {
            let key = fields.string(32767)?;
            if let Some(index) = PATTERNS.iter().position(|&(_, pattern)| key == pattern) {
                self.0[index] = Some(id);
            }
            match fields.byte()? {
                0 => {}
                1 => {
                    nbt::anonymous(&mut fields)?;
                }
                _ => anyhow::bail!("Invalid banner registry entry flag"),
            }
        }
        fields.finish()
    }

    pub(super) fn fill_missing(&self, mut fields: Fields<'_>, packet_id: u8) -> Result<Vec<u8>> {
        let registries = fields.int()?;
        ensure!(
            registries <= fields.rest().len() / 2,
            "Invalid tag registry count"
        );
        let mut output = vec![packet_id];
        varint(registries, &mut output);
        for _ in 0..registries {
            let key = fields.string(32767)?;
            let count = fields.int()?;
            let entries = fields.rest();
            ensure!(count <= entries.len() / 2, "Invalid registry tag count");
            let mut missing = self.0;
            for _ in 0..count {
                let tag = fields.string(32767)?;
                if let Some(index) = PATTERNS.iter().position(|&(name, _)| name == tag) {
                    missing[index] = None;
                }
                let size = fields.int()?;
                ensure!(size <= fields.rest().len(), "Invalid registry tag size");
                for _ in 0..size {
                    fields.int()?;
                }
            }
            if key != REGISTRY {
                missing.fill(None);
            }
            string(key, &mut output);
            varint(count + missing.iter().flatten().count(), &mut output);
            output.extend_from_slice(&entries[..entries.len() - fields.rest().len()]);
            for ((name, _), id) in PATTERNS.into_iter().zip(missing) {
                if let Some(id) = id {
                    string(name, &mut output);
                    varint(1, &mut output);
                    varint(id, &mut output);
                }
            }
        }
        fields.finish()?;
        Ok(output)
    }
}

#[test]
fn adds_only_missing_tags_using_the_backend_entry_order() -> Result<()> {
    let mut registry = Vec::new();
    string(REGISTRY, &mut registry);
    registry.push(3);
    for entry in [
        "example:custom",
        "minecraft:curly_border",
        "minecraft:bricks",
    ] {
        string(entry, &mut registry);
        registry.push(0);
    }
    let mut tags = BannerTags::default();
    tags.register(Fields::new(&registry))?;

    let mut existing = vec![1];
    string(REGISTRY, &mut existing);
    existing.push(1);
    string(PATTERNS[1].0, &mut existing);
    existing.extend([1, 0]);
    let frame = tags.fill_missing(Fields::new(&existing), 0x0d)?;
    let mut fields = Fields::new(&frame[1..]);
    assert_eq!(fields.int()?, 1);
    assert_eq!(fields.string(32767)?, REGISTRY);
    assert_eq!(fields.int()?, 2);
    assert_eq!(fields.string(32767)?, PATTERNS[1].0);
    assert_eq!(fields.take(2)?, [1, 0]);
    assert_eq!(fields.string(32767)?, PATTERNS[0].0);
    assert_eq!(fields.take(2)?, [1, 2]);
    fields.finish()
}
