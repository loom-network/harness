use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

const STEP_WITH_POSITION: usize = 2;
const DEFAULT_STEP_TICKS: usize = 3;

pub(super) fn relative(payload: &[u8], output: &mut Vec<u8>, rotation: bool) -> Result<()> {
    let mut fields = Fields::new(payload);
    let entity = fields.int()?;
    let movement = fields.take(if rotation { 8 } else { 6 })?;
    let grounded = fields.byte()?;
    ensure!(grounded <= 1, "Invalid entity ground flag");
    fields.finish()?;
    varint(entity, output);
    varint(STEP_WITH_POSITION | usize::from(grounded), output);
    varint(DEFAULT_STEP_TICKS, output);
    output.extend_from_slice(movement);
    Ok(())
}

pub(super) fn rotate(payload: &[u8], output: &mut Vec<u8>) -> Result<()> {
    let mut fields = Fields::new(payload);
    varint(fields.int()?, output);
    let angles = fields.take(2)?;
    let grounded = fields.byte()?;
    ensure!(grounded <= 1, "Invalid entity ground flag");
    fields.finish()?;
    output.push(grounded);
    output.extend_from_slice(angles);
    Ok(())
}

pub(super) fn synchronize(payload: &[u8], output: &mut Vec<u8>) -> Result<()> {
    let mut fields = Fields::new(payload);
    varint(fields.int()?, output);
    // A single interpolation step at the absolute position.
    output.extend([1, 1]);
    output.extend_from_slice(fields.take(24)?);
    varint(DEFAULT_STEP_TICKS, output);
    fields.take(24)?;
    output.extend_from_slice(fields.take(8)?);
    let grounded = fields.byte()?;
    ensure!(grounded <= 1, "Invalid entity ground flag");
    fields.finish()?;
    output.push(grounded);
    Ok(())
}

#[test]
fn preserves_relative_position_rotation_and_ground_state() -> Result<()> {
    let mut output = Vec::new();
    relative(&[47, 1, 2, 3, 4, 5, 6, 7, 8, 1], &mut output, true)?;
    assert_eq!(output, [47, 3, 3, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert!(relative(&[47, 1, 2, 3, 4, 5, 6, 2], &mut Vec::new(), false).is_err());
    Ok(())
}

#[test]
fn retains_the_ground_flag_after_absolute_interpolation() -> Result<()> {
    let mut legacy = vec![47];
    legacy.extend([5; 24]);
    legacy.extend([9; 24]);
    legacy.extend([7; 8]);
    legacy.push(1);

    let mut output = Vec::new();
    synchronize(&legacy, &mut output)?;
    let mut expected = vec![47, 1, 1];
    expected.extend([5; 24]);
    expected.push(3);
    expected.extend([7; 8]);
    expected.push(1);
    assert_eq!(output, expected);
    Ok(())
}
