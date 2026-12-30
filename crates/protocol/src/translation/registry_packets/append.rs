use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};

use super::super::nbt;

/// Appends required vanilla entries while preserving every backend registry index.
pub(super) fn required(payload: &[u8], supplemental: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut original = Fields::new(payload);
    let name = original.string(32767)?;
    let count = original.int()?;
    let entries = original.rest();
    let known = keys(&mut original, count)?;

    let mut supplemental = Fields::new(supplemental);
    ensure!(supplemental.int()? == 7, "Expected a registry packet");
    ensure!(
        supplemental.string(32767)? == name,
        "Registry name mismatch"
    );
    let available = supplemental.int()?;
    let mut additional = Vec::new();
    for _ in 0..available {
        let start = supplemental.rest();
        let key = read_entry(&mut supplemental)?;
        if !known.contains(&key) {
            additional.push(&start[..start.len() - supplemental.rest().len()]);
        }
    }
    supplemental.finish()?;
    if additional.is_empty() {
        return Ok(None);
    }
    let mut output =
        Vec::with_capacity(payload.len() + additional.iter().map(|e| e.len()).sum::<usize>());
    string(name, &mut output);
    varint(count + additional.len(), &mut output);
    output.extend_from_slice(entries);
    for entry in additional {
        output.extend_from_slice(entry);
    }
    Ok(Some(output))
}

fn keys<'a>(fields: &mut Fields<'a>, count: usize) -> Result<Vec<&'a str>> {
    ensure!(
        count <= fields.rest().len() / 2,
        "Invalid registry entry count"
    );
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        keys.push(read_entry(fields)?);
    }
    fields.finish()?;
    Ok(keys)
}

fn read_entry<'a>(fields: &mut Fields<'a>) -> Result<&'a str> {
    let key = fields.string(32767)?;
    match fields.byte()? {
        0 => {}
        1 => {
            nbt::anonymous(fields)?;
        }
        _ => anyhow::bail!("Invalid registry entry presence flag"),
    }
    Ok(key)
}

#[test]
fn required_entries_preserve_existing_indexes_and_definitions() -> Result<()> {
    let mut original = Vec::new();
    string("minecraft:trim_material", &mut original);
    let count_offset = original.len();
    original.push(1);
    string("test:custom", &mut original);
    original.extend([1, 10, 0]);
    let supplemental = include_bytes!("../../../registries/775/trim_material.bin");
    let output = required(&original, supplemental)?.expect("missing registry entry");
    assert_eq!(output[count_offset], 2);
    assert!(output[count_offset + 1..].starts_with(&original[count_offset + 1..]));
    assert_eq!(required(&output, supplemental)?, None);
    Ok(())
}
