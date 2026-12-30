use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};

use super::super::{nbt, registry_packets::utf};
use super::enchantments;

pub(in crate::translation) const ADDITIONAL: &[&[u8]] = &[
    include_bytes!("../../../registries/777/decorated_pot_pattern.bin"),
    include_bytes!("../../../registries/777/block_transformer.bin"),
];

pub(super) fn rewrite(payload: &[u8], output: &mut Vec<u8>) -> Result<()> {
    let mut fields = Fields::new(payload);
    let registry = fields.string(32767)?;
    let entry = match registry {
        "minecraft:trim_material" => trim,
        "minecraft:enchantment" => enchantments::rewrite,
        _ => {
            output.extend_from_slice(payload);
            return Ok(());
        }
    };
    string(registry, output);
    let count = fields.int()?;
    ensure!(
        count <= fields.rest().len() / 2,
        "Invalid registry entry count"
    );
    varint(count, output);
    for _ in 0..count {
        string(fields.string(32767)?, output);
        let present = fields.byte()?;
        ensure!(present <= 1, "Invalid registry entry presence flag");
        output.push(present);
        if present == 1 {
            entry(&mut fields, output)?;
        }
    }
    fields.finish()
}

fn trim(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    ensure!(fields.byte()? == 10, "Expected trim material data");
    output.push(10);
    loop {
        let start = fields.rest();
        let tag = fields.byte()?;
        if tag == 0 {
            output.push(0);
            return Ok(());
        }
        let key = nbt::name(fields)?;
        if key == b"asset_name" {
            ensure!(tag == 8, "Invalid material asset name");
            let value = std::str::from_utf8(nbt::name(fields)?)?;
            let (namespace, name) = value.split_once(':').unwrap_or(("minecraft", value));
            output.push(8);
            utf("palette_id", output);
            utf(&format!("{namespace}:trim/{name}"), output);
        } else {
            nbt::child(fields, tag)?;
            output.extend_from_slice(&start[..start.len() - fields.rest().len()]);
        }
    }
}
