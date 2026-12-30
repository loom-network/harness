use super::{Target, bounded_count, encoded_string, inventory};
use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

pub(super) fn pot(fields: &mut Fields<'_>, output: &mut Vec<u8>, target: Target) -> Result<()> {
    let count = bounded_count(fields)?;
    if target < Target::Java263 {
        varint(count, output);
        for _ in 0..count {
            inventory::item_id(fields, output, target)?;
        }
        return Ok(());
    }
    ensure!(matches!(count, 0 | 4), "Invalid decorated pot side count");
    for side in 0..4 {
        output.push(u8::from(side < count));
        if side < count {
            inventory::item_id(fields, output, target)?;
            output.extend([1, 0, 0]); // One item with an empty component patch.
        }
    }
    Ok(())
}

pub(super) fn banner(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let count = bounded_count(fields)?;
    varint(count, output);
    for _ in 0..count {
        let pattern = fields.int()?;
        varint(pattern, output);
        if pattern == 0 {
            output.extend_from_slice(encoded_string(fields)?);
            output.extend_from_slice(encoded_string(fields)?);
        }
        let color = fields.int()?;
        ensure!(color <= 15, "Invalid banner layer color");
        varint(color, output);
    }
    Ok(())
}

#[test]
fn encodes_four_pottery_sides_as_optional_item_templates() -> Result<()> {
    let mut output = Vec::new();
    let legacy = [4, 1, 1, 1, 1];
    pot(&mut Fields::new(&legacy), &mut output, Target::Java262)?;
    assert_eq!(output, legacy);
    for target in [Target::Java263, Target::Java2641] {
        output.clear();
        pot(&mut Fields::new(&legacy), &mut output, target)?;
        assert_eq!(output, [1, 1, 1, 0, 0].repeat(4));
        output.clear();
        pot(&mut Fields::new(&[0]), &mut output, target)?;
        assert_eq!(output, [0; 4]);
    }
    Ok(())
}
