use super::{component, slot};
use crate::packet::varint;
use anyhow::{Result, ensure};
use harness_ui::Menu;

pub struct Grid {
    pub slots: Vec<Vec<u8>>,
}

impl Grid {
    pub fn encode(menu: &Menu) -> Result<Self> {
        menu.validate()?;
        let empty = match &menu.filler {
            Some(item) => slot(item)?,
            None => vec![0],
        };
        let mut slots = vec![empty; menu.rows as usize * 9];
        if let Some(border) = &menu.border {
            let border = slot(border)?;
            let length = slots.len();
            for (index, cell) in slots.iter_mut().enumerate() {
                if index < 9 || index >= length - 9 || matches!(index % 9, 0 | 8) {
                    *cell = border.clone();
                }
            }
        }
        for button in &menu.buttons {
            slots[button.slot as usize] = slot(&button.item)?;
        }
        ensure!(
            slots.iter().map(Vec::len).sum::<usize>() <= 512 * 1024,
            "Menu too large"
        );
        Ok(Self { slots })
    }
}

pub fn open(id: u8, menu: &Menu) -> Result<Vec<u8>> {
    let mut packet = vec![0x33];
    varint(id.into(), &mut packet);
    varint(usize::from(menu.rows - 1), &mut packet);
    component(&menu.title, &mut packet)?;
    Ok(packet)
}

pub fn close(id: u8) -> Vec<u8> {
    vec![0x12, id]
}

pub fn contents(id: u8, revision: usize, grid: &Grid) -> Vec<u8> {
    let mut packet = vec![0x13, id];
    varint(revision, &mut packet);
    varint(grid.slots.len(), &mut packet);
    for slot in &grid.slots {
        packet.extend_from_slice(slot);
    }
    // The client already shares its inventory with the bottom rows of an open menu.
    // Sending empty slots there would clear that shared view. Only reset the menu cursor.
    packet.push(0);
    packet
}

pub fn update(id: u8, revision: usize, index: usize, item: &[u8]) -> Vec<u8> {
    let mut packet = vec![0x15, id];
    varint(revision, &mut packet);
    packet.extend_from_slice(&(index as i16).to_be_bytes());
    packet.extend_from_slice(item);
    packet
}
