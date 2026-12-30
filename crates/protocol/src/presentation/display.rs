use super::{component, slot};
use crate::{packet::varint, registry};
use anyhow::{Result, ensure};
use harness_ui::display::{Content, Display};
use uuid::Uuid;

pub(super) fn spawn(id: u32, entity: &str, position: [f64; 3], uuid: Uuid) -> Result<Vec<u8>> {
    let mut packet = vec![1];
    varint(id as usize, &mut packet);
    packet.extend_from_slice(uuid.as_bytes());
    varint(registry::entity(entity)?, &mut packet);
    for value in position {
        ensure!(value.abs() <= 30_000_000.0, "Invalid display position");
        packet.extend_from_slice(&value.to_be_bytes());
    }
    packet.extend([0; 10]);
    Ok(packet)
}

pub(super) fn metadata(id: u32) -> Vec<u8> {
    let mut packet = vec![0x58];
    varint(id as usize, &mut packet);
    packet
}

pub fn display(id: u32, request: &Display, uuid: Uuid) -> Result<Vec<Vec<u8>>> {
    ensure!(
        request.billboard <= 3 && request.id.len() <= 64 && !request.id.is_empty(),
        "Invalid display"
    );
    if let Content::Npc { npc } = &request.content {
        return super::npc::npc(id, uuid, request.position, npc);
    }
    let mut data = metadata(id);
    data.extend([12, 29]);
    for value in request.scale {
        ensure!((0.01..=16.).contains(&value), "Invalid scale");
        data.extend(value.to_be_bytes());
    }
    data.extend([15, 0, request.billboard]);
    let name = match &request.content {
        Content::Npc { .. } => unreachable!(),
        Content::Text { text } => {
            data.extend([23, 5]);
            component(text, &mut data)?;
            "text_display"
        }
        Content::Item { item } => {
            data.extend([23, 7]);
            data.extend(slot(item)?);
            "item_display"
        }
        Content::Block { state } => {
            ensure!(*state <= 26683, "Invalid block state");
            data.extend([23, 14]);
            varint(*state as usize, &mut data);
            "block_display"
        }
    };
    data.push(255);
    let mut packets = vec![spawn(id, name, request.position, uuid)?, data];
    if let Some([width, height]) = request.hitbox {
        let mut hitbox = metadata(id + 1);
        for (index, size) in [(8, width), (9, height)] {
            ensure!((0.01..=8.).contains(&size), "Invalid hitbox");
            hitbox.extend([index, 3]);
            hitbox.extend(size.to_be_bytes());
        }
        hitbox.extend([10, 8, 1, 255]);
        packets.extend([
            spawn(id + 1, "interaction", request.position, Uuid::new_v4())?,
            hitbox,
        ]);
    }
    Ok(packets)
}

pub fn destroy(id: u32, hitbox: bool) -> Vec<u8> {
    let mut packet = vec![0x42, if hitbox { 2 } else { 1 }];
    varint(id as usize, &mut packet);
    if hitbox {
        varint(id as usize + 1, &mut packet);
    }
    packet
}
