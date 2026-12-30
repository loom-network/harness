use crate::packet::{Fields, varint};
use anyhow::Result;

pub(super) fn spawn(payload: &[u8], output: &mut Vec<u8>) -> Result<()> {
    let mut fields = Fields::new(payload);
    fields.int()?;
    fields.take(16)?;
    fields.int()?;
    fields.take(24)?;
    let motion_index = payload.len() - fields.rest().len();
    fields.take(3)?;
    fields.int()?;
    let angles_and_data = &payload[motion_index..payload.len() - fields.rest().len()];
    output.extend_from_slice(&payload[..motion_index]);
    velocity(&mut fields, output)?;
    output.extend_from_slice(angles_and_data);
    fields.finish()
}

pub(super) fn entity_velocity(payload: &[u8], output: &mut Vec<u8>) -> Result<()> {
    let mut fields = Fields::new(payload);
    varint(fields.int()?, output);
    velocity(&mut fields, output)?;
    fields.finish()
}

fn velocity(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let raw: [u8; 6] = fields.take(6)?.try_into()?;
    let [x, y, z] = raw.as_chunks::<2>().0 else {
        unreachable!("A velocity has three coordinates");
    };
    let components = [x, y, z].map(|axis| f64::from(i16::from_be_bytes(*axis)) / 8000.0);
    let scale = components
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max)
        .ceil() as u8;
    if scale == 0 {
        output.push(0);
        return Ok(());
    }
    let extra_scale = scale >> 2;
    let flags = (scale & 3) | (u8::from(extra_scale != 0) << 2);
    let mut packed = u64::from(flags);
    for (axis, component) in components.into_iter().enumerate() {
        let normalized = component / f64::from(scale);
        let encoded = ((normalized + 1.0) * 16383.0).round() as u64;
        packed |= encoded << (3 + 15 * axis);
    }
    // The low sixteen bits are little-endian, followed by the high bits in network order.
    output.extend((packed as u16).to_le_bytes());
    output.extend(((packed >> 16) as u32).to_be_bytes());
    if extra_scale != 0 {
        varint(extra_scale.into(), output);
    }
    Ok(())
}

#[test]
fn compresses_velocity_with_optional_scale_extension() -> Result<()> {
    for (legacy, expected) in [
        ([0, 0, 0], &[0][..]),
        ([8000, -8000, 0], &[0xf1, 0xff, 0x7f, 0xfe, 0, 3]),
        (
            [32767, -8192, 1000],
            &[0x65, 0xa3, 0x83, 0x32, 0xcb, 0x93, 1],
        ),
    ] {
        let raw = legacy
            .into_iter()
            .flat_map(i16::to_be_bytes)
            .collect::<Vec<_>>();
        let mut output = Vec::new();
        velocity(&mut Fields::new(&raw), &mut output)?;
        assert_eq!(output, expected);
    }
    Ok(())
}
