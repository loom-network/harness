use anyhow::{Context, Result};
use std::{collections::HashMap, sync::OnceLock};

fn id(
    table: &'static str,
    cache: &'static OnceLock<HashMap<&'static str, usize>>,
    name: &str,
) -> Result<usize> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    cache
        .get_or_init(|| {
            table
                .split_whitespace()
                .enumerate()
                .map(|(id, name)| (name, id))
                .collect()
        })
        .get(name)
        .copied()
        .with_context(|| format!("Unknown Minecraft 1.21.1 registry key {name}"))
}

macro_rules! registry {
    ($name:ident, $file:literal) => {
        pub fn $name(name: &str) -> Result<usize> {
            static IDS: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
            id(
                include_str!(concat!("../registries/767/", $file)),
                &IDS,
                name,
            )
        }
    };
}

registry!(item, "items.txt");
registry!(enchantment, "enchantments.txt");
registry!(particle, "particles.txt");
registry!(entity, "entities.txt");
registry!(effect, "effects.txt");
