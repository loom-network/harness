use super::{Flow, Registry, Target, inventory, nbt, particles};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail, ensure};

pub(super) fn values(
    fields: &mut Fields<'_>,
    indices: &[i8],
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    loop {
        let index = fields.byte()?;
        if index == 0xff {
            output.push(0xff);
            break;
        }
        let kind = fields.int()?;
        if matches!(indices.get(usize::from(index)), Some(-1))
            || (kind == 16 && target >= Target::Java1219)
        {
            value(kind, fields, &mut Vec::new(), target)?;
            continue;
        }
        output.push(
            indices
                .get(usize::from(index))
                .map_or(index, |mapped| *mapped as u8),
        );
        let modern = match kind {
            0..=30 if target < Target::Java1215 => kind,
            0..=22 => kind,
            23 => 24,
            24 => 26,
            25..=30 => kind + 4,
            _ => bail!("Unknown legacy metadata type {kind}"),
        };
        let mapped = if target >= Target::Java1219 {
            match modern {
                17..=32 => modern - 1,
                33..=34 => modern + 1,
                _ => modern,
            }
        } else {
            modern
        };
        let mapped = mapped + usize::from(target >= Target::Java12111 && mapped >= 28);
        let mapped = if target >= Target::Java261 {
            mapped
                + match mapped {
                    0..=21 => 0,
                    22 => 1,
                    23..=26 => 2,
                    27 => 3,
                    _ => 4,
                }
        } else {
            mapped
        };
        varint(mapped, output);
        value(kind, fields, output, target)?;
    }
    Ok(())
}

fn value(kind: usize, fields: &mut Fields<'_>, output: &mut Vec<u8>, target: Target) -> Result<()> {
    match kind {
        0 | 8 => output.push(fields.byte()?),
        1 | 12 | 20..=22 | 24 | 27 | 28 => varint(fields.int()?, output),
        2 => copy_long(fields, output)?,
        3 => output.extend_from_slice(fields.take(4)?),
        4 => copy_string(fields, output)?,
        5 | 16 => output.extend_from_slice(nbt::anonymous(fields)?),
        6 | 11 | 13 | 25 => {
            let present = fields.byte()?;
            ensure!(present <= 1, "Invalid optional metadata flag");
            output.push(present);
            if present == 1 {
                match kind {
                    6 => output.extend_from_slice(nbt::anonymous(fields)?),
                    11 => output.extend_from_slice(fields.take(8)?),
                    13 => output.extend_from_slice(fields.take(16)?),
                    25 => {
                        copy_string(fields, output)?;
                        output.extend_from_slice(fields.take(8)?);
                    }
                    _ => unreachable!(),
                }
            }
        }
        7 => inventory::slot(fields, output, 0, target)?,
        9 | 29 => output.extend_from_slice(fields.take(12)?),
        10 => output.extend_from_slice(fields.take(8)?),
        14 | 15 => {
            let id = fields.int()?;
            let mapped = if kind == 15 && id == 0 {
                0
            } else {
                let offset = usize::from(kind == 15);
                target
                    .registry_id(Registry::BlockState, Flow::Clientbound, id - offset)
                    .context("Unknown metadata block state")?
                    + offset
            };
            varint(mapped, output);
        }
        17 => particles::particle(fields, output, target)?,
        18 => {
            let count = fields.int()?;
            ensure!(
                count <= fields.rest().len(),
                "Invalid metadata particle count"
            );
            varint(count, output);
            for _ in 0..count {
                particles::particle(fields, output, target)?;
            }
        }
        19 => {
            for _ in 0..3 {
                varint(fields.int()?, output);
            }
        }
        23 | 26 => {
            let holder = fields.int()?;
            ensure!(
                holder > 0,
                "Inline legacy entity variants require a registry entry"
            );
            varint(
                if kind == 23 && target >= Target::Java1215 {
                    holder - 1
                } else {
                    holder
                },
                output,
            );
        }
        30 => output.extend_from_slice(fields.take(16)?),
        _ => bail!("Unknown legacy metadata type {kind}"),
    }
    Ok(())
}

fn copy_long(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    for _ in 0..10 {
        let byte = fields.byte()?;
        output.push(byte);
        if byte < 128 {
            return Ok(());
        }
    }
    bail!("Invalid metadata VarLong")
}

fn copy_string(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let start = fields.rest();
    fields.string(32767)?;
    output.extend_from_slice(&start[..start.len() - fields.rest().len()]);
    Ok(())
}

#[test]
fn skips_the_removed_compound_metadata_type_and_remaps_particles() -> Result<()> {
    let mut fields = Fields::new(&[1, 16, 10, 0, 2, 17, 0, 0xff]);
    let mut output = Vec::new();
    values(&mut fields, &[], &mut output, Target::Java1219)?;
    assert_eq!(output, [2, 16, 0, 0xff]);
    fields.finish()
}
