use crate::packet::{Fields, varint};
use anyhow::Result;
use std::ops::RangeInclusive;

/// Harness allocates virtual screens outside the backends' container ID range.
pub const VIRTUAL_WINDOW_IDS: RangeInclusive<u8> = 101..=127;

/// Reads only the interaction header. Harness owns the virtual slots and their contents.
pub fn virtual_window_click(payload: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let id = fields.int()?;
    let Ok(id) = u8::try_from(id) else {
        return Ok(None);
    };
    if !VIRTUAL_WINDOW_IDS.contains(&id) {
        return Ok(None);
    }
    let mut output = vec![0x0e, id];
    varint(fields.int()?, &mut output);
    output.extend_from_slice(fields.take(3)?);
    varint(fields.int()?, &mut output);
    Ok(Some(output))
}

#[test]
fn only_normalizes_clicks_for_harness_owned_windows() -> Result<()> {
    let mut click = [101, 9, 0, 10, 1, 0, 1, 0, 5, 0, 0];
    assert_eq!(
        virtual_window_click(&click)?,
        Some(vec![0x0e, 101, 9, 0, 10, 1, 0])
    );
    click[0] = 65;
    assert_eq!(virtual_window_click(&click)?, None);
    assert!(virtual_window_click(&[101, 9, 0]).is_err());
    Ok(())
}
