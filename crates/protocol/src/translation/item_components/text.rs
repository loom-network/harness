use super::{Target, boolean, bounded_count, encoded_string, nbt};
use crate::packet::{Fields, varint};
use anyhow::Result;

fn optional_string(fields: &mut Fields<'_>, bytes: &mut Vec<u8>) -> Result<()> {
    let present = boolean(fields)?;
    bytes.push(present);
    if present == 1 {
        bytes.extend_from_slice(encoded_string(fields)?);
    }
    Ok(())
}

pub(super) fn profile(fields: &mut Fields<'_>, bytes: &mut Vec<u8>, target: Target) -> Result<()> {
    if target >= Target::Java1219 {
        bytes.push(0); // Partial profile preserving all supplied fields.
    }
    optional_string(fields, bytes)?;
    let uuid = boolean(fields)?;
    bytes.push(uuid);
    if uuid == 1 {
        bytes.extend_from_slice(fields.take(16)?);
    }
    let count = bounded_count(fields)?;
    varint(count, bytes);
    for _ in 0..count {
        bytes.extend_from_slice(encoded_string(fields)?);
        bytes.extend_from_slice(encoded_string(fields)?);
        optional_string(fields, bytes)?;
    }
    if target >= Target::Java1219 {
        bytes.extend([0; 4]); // No skin patch overrides.
    }
    Ok(())
}

pub(super) fn book(fields: &mut Fields<'_>, bytes: &mut Vec<u8>, written: bool) -> Result<()> {
    if written {
        bytes.extend_from_slice(encoded_string(fields)?);
        optional_string(fields, bytes)?;
        bytes.extend_from_slice(encoded_string(fields)?);
        varint(fields.int()?, bytes);
    }
    let count = bounded_count(fields)?;
    varint(count, bytes);
    for _ in 0..count {
        if written {
            bytes.extend_from_slice(nbt::anonymous(fields)?);
            let filtered = boolean(fields)?;
            bytes.push(filtered);
            if filtered == 1 {
                bytes.extend_from_slice(nbt::anonymous(fields)?);
            }
        } else {
            bytes.extend_from_slice(encoded_string(fields)?);
            optional_string(fields, bytes)?;
        }
    }
    if written {
        bytes.push(boolean(fields)?);
    }
    Ok(())
}
