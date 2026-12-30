pub(super) mod tree;

use crate::packet::Fields;
use anyhow::{Result, bail, ensure};

const MAX_DEPTH: usize = 64;

pub(super) fn name<'a>(fields: &mut Fields<'a>) -> Result<&'a [u8]> {
    let length = u16::from_be_bytes(fields.take(2)?.try_into()?);
    fields.take(length.into())
}

pub(super) fn array<'a>(fields: &mut Fields<'a>, width: usize) -> Result<&'a [u8]> {
    let count = length(fields)?;
    let bytes = count
        .checked_mul(width)
        .ok_or_else(|| anyhow::anyhow!("NBT array too large"))?;
    fields.take(bytes)
}

pub(super) fn anonymous<'a>(fields: &mut Fields<'a>) -> Result<&'a [u8]> {
    let data = fields.rest();
    let tag = fields.byte()?;
    if tag != 0 {
        skip(fields, tag, 0)?;
    }
    Ok(&data[..data.len() - fields.rest().len()])
}

pub(super) fn child<'a>(fields: &mut Fields<'a>, tag: u8) -> Result<&'a [u8]> {
    let data = fields.rest();
    skip(fields, tag, 1)?;
    Ok(&data[..data.len() - fields.rest().len()])
}

pub(super) fn length(fields: &mut Fields<'_>) -> Result<usize> {
    let length = i32::from_be_bytes(fields.take(4)?.try_into()?);
    Ok(usize::try_from(length)?)
}

fn skip(fields: &mut Fields<'_>, tag: u8, depth: usize) -> Result<()> {
    ensure!(depth < MAX_DEPTH, "NBT nesting limit exceeded");
    match tag {
        1 => fields.take(1)?,
        2 => fields.take(2)?,
        3 | 5 => fields.take(4)?,
        4 | 6 => fields.take(8)?,
        7 => array(fields, 1)?,
        8 => name(fields)?,
        9 => {
            let child = fields.byte()?;
            let count = length(fields)?;
            ensure!(count <= fields.rest().len(), "Invalid NBT list length");
            for _ in 0..count {
                skip(fields, child, depth + 1)?;
            }
            return Ok(());
        }
        10 => {
            loop {
                let child = fields.byte()?;
                if child == 0 {
                    break;
                }
                name(fields)?;
                skip(fields, child, depth + 1)?;
            }
            return Ok(());
        }
        11 => array(fields, 4)?,
        12 => array(fields, 8)?,
        _ => bail!("Unknown NBT tag {tag}"),
    };
    Ok(())
}
