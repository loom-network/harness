use super::{Flow, Registry, Target, inventory};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail, ensure};

pub(super) fn world(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = vec![fields.byte()?, 0];
    output.extend_from_slice(fields.take(44)?);
    particle(&mut fields, &mut output, target)?;
    fields.finish()?;
    Ok(output)
}

pub(super) fn particle(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    let original = fields.int()?;
    let id = target
        .registry_id(Registry::Particle, Flow::Clientbound, original)
        .context("Unknown particle")?;
    varint(id, output);
    match original {
        1 | 2 | 28 | 105 => {
            let id = target
                .registry_id(Registry::BlockState, Flow::Clientbound, fields.int()?)
                .context("Unknown particle block state")?;
            varint(id, output);
        }
        13 | 14 => {
            let from = color(fields)?;
            let scale = fields.take(4)?;
            output.extend(from.to_be_bytes());
            if original == 14 {
                output.extend(color(fields)?.to_be_bytes());
            }
            output.extend_from_slice(scale);
        }
        20 | 35 => output.extend_from_slice(fields.take(4)?),
        44 => inventory::slot(fields, output, 0, target)?,
        45 => {
            let source = fields.int()?;
            varint(source, output);
            match source {
                0 => output.extend_from_slice(fields.take(8)?),
                1 => {
                    varint(fields.int()?, output);
                    output.extend_from_slice(fields.take(4)?);
                }
                _ => bail!("Unknown vibration source"),
            }
            varint(fields.int()?, output);
        }
        99 => varint(fields.int()?, output),
        _ => {}
    }
    Ok(())
}

fn color(fields: &mut Fields<'_>) -> Result<u32> {
    let mut result = 0;
    for _ in 0..3 {
        let value = f32::from_be_bytes(fields.take(4)?.try_into()?);
        ensure!(value.is_finite(), "Invalid dust color");
        result = (result << 8) | (value.clamp(0.0, 1.0) * 255.0) as u32;
    }
    Ok(result)
}
