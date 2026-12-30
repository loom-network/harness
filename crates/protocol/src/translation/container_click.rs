use super::Target;
use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

const MAX_CHANGED_SLOTS: usize = 128;
const RESYNC_REVISION: usize = u32::MAX as usize;

pub fn player_inventory_resync() -> Vec<u8> {
    let mut output = vec![0x0e, 0]; // Click in the player inventory.
    varint(RESYNC_REVISION, &mut output);
    // Quick-move on slot -1 is a no-op on 1.21.1 and the stale revision requests a snapshot.
    output.extend([255, 255, 0, 1, 0, 0]);
    output
}

pub(super) fn rewrite(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let window = u8::try_from(fields.int()?)?;
    fields.int()?; // The client's predicted revision is local to its inventory view.
    let slot_and_button = fields.take(3)?;
    let action = fields.int()?;
    ensure!(action <= 6, "Invalid container click action");
    let changed = fields.int()?;
    ensure!(
        changed <= MAX_CHANGED_SLOTS && fields.rest().len() > changed * 3,
        "Invalid container click predictions"
    );
    if target >= Target::Java1215 {
        for _ in 0..changed {
            fields.take(2)?;
            hashed_stack(&mut fields)?;
        }
        hashed_stack(&mut fields)?;
        fields.finish()?;
    }
    // A stale revision asks Loom to run the click on its own screen and sync the result.
    // Its tracking snapshot is discarded on that path, so no predicted items are needed.
    let mut output = vec![window];
    varint(RESYNC_REVISION, &mut output);
    output.extend_from_slice(slot_and_button);
    varint(action, &mut output);
    output.extend([0, 0]); // No changed slots, empty predicted cursor.
    Ok(output)
}

fn hashed_stack(fields: &mut Fields<'_>) -> Result<()> {
    let present = fields.byte()?;
    ensure!(present <= 1, "Invalid predicted stack flag");
    if present == 0 {
        return Ok(());
    }
    fields.int()?; // Item ID.
    fields.int()?; // Stack size.
    let added = fields.int()?;
    ensure!(added <= fields.rest().len() / 5, "Invalid added components");
    for _ in 0..added {
        fields.int()?;
        fields.take(4)?;
    }
    let removed = fields.int()?;
    ensure!(removed <= fields.rest().len(), "Invalid removed components");
    for _ in 0..removed {
        fields.int()?;
    }
    Ok(())
}

#[test]
fn forwards_the_click_and_requests_an_authoritative_snapshot() -> Result<()> {
    let click = [
        42, 9, 0, 25, 1, 0, 1, 0, 25, 1, 3, 7, 1, 6, 0, 1, 2, 3, 0, 0,
    ];
    let expected = [42, 255, 255, 255, 255, 15, 0, 25, 1, 0, 0, 0];
    assert_eq!(rewrite(&click, Target::Java264)?, expected);
    let click = [42, 9, 0, 25, 1, 0, 1, 0, 25, 7, 3, 0, 0, 0];
    assert_eq!(rewrite(&click, Target::Java1213)?, expected);
    Ok(())
}

#[test]
fn rejects_malformed_clicks() {
    for click in [
        &[0, 1, 0, 25, 1, 7, 0, 0][..],
        &[0, 1, 0, 25, 1, 0, 0, 2],
        &[0, 1, 0, 25, 1, 0, 0, 1, 1, 1, 1, 1, 0],
        &[0, 1, 0, 25, 1, 0, 0, 0, 0],
    ] {
        assert!(rewrite(click, Target::Java264).is_err(), "{click:?}");
    }
}
