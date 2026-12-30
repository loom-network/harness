use super::{Target, inventory, nbt};
use crate::packet::{Fields, varint};
use anyhow::{Result, bail, ensure};

pub(super) fn advancements(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = vec![boolean(&mut fields)?];
    let count = fields.int()?;
    ensure!(count <= fields.rest().len(), "Invalid advancement count");
    varint(count, &mut output);
    let positioned = target >= Target::Java263;
    for _ in 0..count {
        copy_string(&mut fields, &mut output)?;
        let parent = boolean(&mut fields)?;
        output.push(parent);
        if parent != 0 {
            copy_string(&mut fields, &mut output)?;
        }
        let display = boolean(&mut fields)?;
        output.push(display);
        let mut position = [0; 8];
        if display != 0 {
            output.extend_from_slice(nbt::anonymous(&mut fields)?);
            output.extend_from_slice(nbt::anonymous(&mut fields)?);
            if positioned {
                inventory::template(&mut fields, &mut output, target)?;
            } else {
                inventory::slot(&mut fields, &mut output, 0, target)?;
            }
            varint(fields.int()?, &mut output);
            let flags = fields.take(4)?;
            output.extend_from_slice(flags);
            if u32::from_be_bytes(flags.try_into()?) & 1 != 0 {
                copy_string(&mut fields, &mut output)?;
            }
            position.copy_from_slice(fields.take(8)?);
            if !positioned {
                output.extend(position);
            }
        }
        let requirements = fields.int()?;
        ensure!(
            requirements <= fields.rest().len(),
            "Invalid advancement requirements"
        );
        varint(requirements, &mut output);
        for _ in 0..requirements {
            copy_strings(&mut fields, &mut output)?;
        }
        output.push(boolean(&mut fields)?);
        if positioned {
            output.extend(position);
        }
    }
    copy_strings(&mut fields, &mut output)?;
    let progress = fields.int()?;
    ensure!(
        progress <= fields.rest().len(),
        "Invalid advancement progress"
    );
    varint(progress, &mut output);
    for _ in 0..progress {
        copy_string(&mut fields, &mut output)?;
        let criteria = fields.int()?;
        ensure!(
            criteria <= fields.rest().len(),
            "Invalid advancement criteria"
        );
        varint(criteria, &mut output);
        for _ in 0..criteria {
            copy_string(&mut fields, &mut output)?;
            let complete = boolean(&mut fields)?;
            output.push(complete);
            if complete != 0 {
                output.extend_from_slice(fields.take(8)?);
            }
        }
    }
    fields.finish()?;
    if target >= Target::Java1215 {
        output.push(1);
    }
    Ok(output)
}

#[test]
fn keeps_the_1_21_4_advancement_packet_boundary() -> Result<()> {
    let reset = [1, 0, 0, 0];
    assert_eq!(advancements(&reset, Target::Java1214)?, reset);
    assert_eq!(advancements(&reset, Target::Java1215)?, [1, 0, 0, 0, 1]);
    Ok(())
}

#[test]
fn puts_advancement_coordinates_after_the_holder_in_26_3() -> Result<()> {
    use crate::packet::string;

    let mut legacy = vec![1, 2];
    string("example:root", &mut legacy);
    legacy.extend([0, 0, 0, 0]); // Parent, display, empty requirements, telemetry.
    string("example:entry", &mut legacy);
    legacy.extend([0, 1]);
    legacy.extend([8, 0, 1, b'T', 8, 0, 1, b'D']);
    legacy.extend([3, 1, 0, 0]); // Three stone blocks with no component patch.
    legacy.extend([0; 5]); // Frame type and display flags.
    let position = [1.5_f32.to_be_bytes(), (-2.0_f32).to_be_bytes()].concat();
    legacy.extend_from_slice(&position);
    legacy.extend([0, 0, 0, 0]); // Empty requirements, telemetry, removals, progress.

    let output = advancements(&legacy, Target::Java263)?;
    let mut fields = Fields::new(&output);
    assert_eq!(fields.take(2)?, [1, 2]);
    assert_eq!(fields.string(32)?, "example:root");
    assert_eq!(fields.take(12)?, [0; 12]);
    assert_eq!(fields.string(32)?, "example:entry");
    assert_eq!(fields.take(2)?, [0, 1]);
    assert_eq!(fields.take(8)?, [8, 0, 1, b'T', 8, 0, 1, b'D']);
    assert_eq!(fields.int()?, 1); // Item ID before count for the icon template.
    assert_eq!(fields.int()?, 3);
    assert_eq!(fields.take(9)?, [0; 9]);
    assert_eq!(fields.take(8)?, position);
    assert_eq!(fields.take(3)?, [0, 0, 1]);
    fields.finish()
}

pub(super) fn team(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = Vec::with_capacity(payload.len());
    copy_string(&mut fields, &mut output)?;
    let mode = fields.byte()?;
    ensure!(mode <= 4, "Invalid scoreboard team mode");
    output.push(mode);
    if matches!(mode, 0 | 2) {
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
        output.push(fields.byte()?);
        let visibility = match fields.string(32767)? {
            "always" => 0,
            "never" => 1,
            "hideForOtherTeams" => 2,
            "hideForOwnTeam" => 3,
            option => bail!("Unknown scoreboard visibility rule {option}"),
        };
        let collision = match fields.string(32767)? {
            "always" => 0,
            "never" => 1,
            "pushOtherTeams" => 2,
            "pushOwnTeam" => 3,
            option => bail!("Unknown scoreboard collision rule {option}"),
        };
        output.extend([visibility, collision]);
        varint(fields.int()?, &mut output);
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
        output.extend_from_slice(nbt::anonymous(&mut fields)?);
    }
    if matches!(mode, 0 | 3 | 4) {
        copy_strings(&mut fields, &mut output)?;
    }
    fields.finish()?;
    Ok(output)
}

fn copy_strings(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let count = fields.int()?;
    ensure!(count <= fields.rest().len(), "Invalid string list length");
    varint(count, output);
    for _ in 0..count {
        copy_string(fields, output)?;
    }
    Ok(())
}

fn copy_string(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let start = fields.rest();
    fields.string(32767)?;
    output.extend_from_slice(&start[..start.len() - fields.rest().len()]);
    Ok(())
}

fn boolean(fields: &mut Fields<'_>) -> Result<u8> {
    let value = fields.byte()?;
    ensure!(value <= 1, "Invalid advancement flag");
    Ok(value)
}
