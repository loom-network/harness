use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

pub(super) fn attack(payload: &[u8], sneaking: bool) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = vec![0x19]; // Use Entity in protocol 774.
    varint(fields.int()?, &mut output);
    output.extend([1, u8::from(sneaking)]);
    fields.finish()?;
    Ok(output)
}

pub(super) fn interact(id: u8, payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = vec![id];
    varint(fields.int()?, &mut output);
    let hand = fields.int()?;
    ensure!(hand <= 1, "Invalid interaction hand");
    let position = vector(&mut fields)?;
    output.push(2);
    for axis in position {
        output.extend(axis.to_be_bytes());
    }
    varint(hand, &mut output);
    let sneaking = fields.byte()?;
    ensure!(sneaking <= 1, "Invalid interaction sneak flag");
    output.push(sneaking);
    fields.finish()?;
    Ok(output)
}

fn vector(fields: &mut Fields<'_>) -> Result<[f32; 3]> {
    let first = fields.byte()?;
    if first == 0 {
        return Ok([0.0; 3]);
    }
    let second = fields.byte()?;
    let high = u32::from_be_bytes(fields.take(4)?.try_into()?);
    let packed = (u64::from(high) << 16) | u64::from(u16::from_le_bytes([first, second]));
    let scale = if first & 4 == 0 { 0 } else { fields.int()? * 4 } + usize::from(first & 3);
    Ok([3, 18, 33].map(|shift| {
        let field = ((packed >> shift) & 0x7fff).min(32766);
        ((field as f64 / 16383.0 - 1.0) * scale as f64) as f32
    }))
}
