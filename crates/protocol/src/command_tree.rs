use crate::packet::Fields;
use anyhow::{Result, bail};

/// Consumes a Java 1.21.1 argument parser's type-specific fields.
pub fn read_argument_payload(fields: &mut Fields<'_>, parser: usize) -> Result<()> {
    match parser {
        1..=4 => {
            let bounds = fields.byte()?;
            let width = if parser == 1 || parser == 3 { 4 } else { 8 };
            fields.take(width * (bounds & 3).count_ones() as usize)?;
        }
        5 => {
            fields.int()?;
        }
        6 | 30 => {
            fields.byte()?;
        }
        42 => {
            fields.take(4)?;
        }
        43..=46 => {
            fields.string(32767)?;
        }
        0..=53 => {}
        _ => bail!("Unknown argument parser {parser}"),
    }
    Ok(())
}
