use crate::packet::Fields;
use anyhow::{Result, ensure};

pub(super) fn spawn(mut fields: Fields<'_>, output: &mut Vec<u8>, login: bool) -> Result<()> {
    let payload = fields.rest();
    super::super::world::dimension(&mut fields, login)?;
    output.extend_from_slice(&payload[..payload.len() - fields.rest().len()]);
    // Block-resolution biome data no longer needs a client-side zoom seed.
    fields.take(8)?;
    let modes = fields.rest();
    ensure!(fields.int()? <= 3, "Invalid current game mode");
    ensure!(fields.int()? <= 4, "Invalid previous game mode");
    output.extend_from_slice(&modes[..modes.len() - fields.rest().len()]);
    ensure!(fields.byte()? <= 1, "Invalid debug world flag");
    output.extend_from_slice(fields.rest());
    Ok(())
}

#[test]
fn removes_the_zoom_seed_and_debug_flag_from_a_respawn() -> Result<()> {
    let mut prefix = vec![2];
    crate::packet::string("minecraft:the_nether", &mut prefix);
    let mut legacy = prefix.clone();
    legacy.extend([0x80; 8]);
    legacy.extend([3, 0, 1, 0, 0, 0, 63, 2]);

    let mut output = Vec::new();
    spawn(Fields::new(&legacy), &mut output, false)?;
    prefix.extend([3, 0, 0, 0, 0, 63, 2]);
    assert_eq!(output, prefix);
    Ok(())
}
