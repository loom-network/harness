use crate::packet::{Fields, varint};
use anyhow::{Result, bail, ensure};

pub(super) fn relative(mut fields: Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    varint(fields.int()?, output);
    let flags = fields.int()?;
    varint(flags, output);
    if flags >> 1 != 0 {
        // Legacy movement starts interpolating as soon as the update arrives.
        output.push(1);
    }
    output.extend_from_slice(fields.rest());
    Ok(())
}

pub(super) fn synchronize(mut fields: Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    varint(fields.int()?, output);
    let path = fields.int()?;
    varint(path, output);
    match path {
        0 => output.extend_from_slice(fields.take(24)?),
        1 => {
            let count = fields.int()?;
            ensure!(
                count <= fields.rest().len() / 25,
                "Invalid entity path length"
            );
            varint(count, output);
            for _ in 0..count {
                output.extend_from_slice(fields.take(24)?);
                varint(fields.int()?, output);
            }
            output.push(1);
        }
        _ => bail!("Unknown entity path type {path}"),
    }
    let yaw = fields.take(4)?;
    let pitch = fields.take(4)?;
    output.extend_from_slice(yaw);
    output.extend_from_slice(pitch);
    // Use the body's yaw until the backend delivers a separate head rotation.
    output.extend_from_slice(yaw);
    output.extend_from_slice(fields.rest());
    Ok(())
}

#[test]
fn adds_immediate_interpolation_and_fallback_head_rotation() -> Result<()> {
    let mut relative_frame = Vec::new();
    relative(Fields::new(&[4, 3, 0, 1, 0, 0, 0, 0]), &mut relative_frame)?;
    assert_eq!(relative_frame, [4, 3, 1, 0, 1, 0, 0, 0, 0]);

    let mut source = vec![4, 1, 1];
    source.extend([0; 24]);
    source.extend([3, 2, 3, 4, 5, 6, 7, 8, 9, 1]);
    let mut output = Vec::new();
    synchronize(Fields::new(&source), &mut output)?;
    assert_eq!(
        &output[27..],
        &[3, 1, 2, 3, 4, 5, 6, 7, 8, 9, 2, 3, 4, 5, 1]
    );
    Ok(())
}
