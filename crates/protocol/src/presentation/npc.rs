use super::{
    display::{metadata, spawn},
    slot,
};
use crate::packet::{string, varint};
use anyhow::{Result, ensure};
use harness_ui::display::Npc;
use uuid::Uuid;

pub fn npc(id: u32, uuid: Uuid, position: [f64; 3], npc: &Npc) -> Result<Vec<Vec<u8>>> {
    ensure!(
        !npc.name.is_empty()
            && npc.name.len() <= 16
            && npc
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "Invalid NPC name"
    );
    let mut profile = vec![0x3e, 9, 1];
    profile.extend_from_slice(uuid.as_bytes());
    string(&npc.name, &mut profile);
    if let Some(texture) = &npc.skin {
        ensure!(
            texture.len() <= 8192 && npc.signature.as_ref().is_none_or(|s| s.len() <= 4096),
            "Invalid skin"
        );
        profile.push(1);
        string("textures", &mut profile);
        string(texture, &mut profile);
        profile.push(u8::from(npc.signature.is_some()));
        if let Some(signature) = &npc.signature {
            string(signature, &mut profile);
        }
    } else {
        profile.push(0);
    }
    profile.push(0);
    let mut entity = spawn(id, "player", position, uuid)?;
    ensure!(npc.yaw.is_finite(), "Invalid yaw");
    let angle = (npc.yaw.rem_euclid(360.) * 256. / 360.) as u8;
    let offset = entity.len() - 9;
    entity[offset] = angle;
    entity[offset + 1] = angle;
    let mut data = metadata(id);
    ensure!(matches!(npc.pose, 0 | 1 | 3 | 5), "Invalid pose");
    data.extend([6, 21, npc.pose, 17, 0, 127, 255]);
    let mut packets = vec![profile, entity, data];
    if !npc.equipment.is_empty() {
        let mut items = vec![0x5b];
        varint(id as usize, &mut items);
        for (index, (key, item)) in npc.equipment.iter().enumerate() {
            let key = key.parse::<u8>()?;
            ensure!(key <= 5, "Invalid equipment slot");
            items.push(
                key | if index + 1 < npc.equipment.len() {
                    0x80
                } else {
                    0
                },
            );
            items.extend(slot(item)?);
        }
        packets.push(items);
    }
    Ok(packets)
}

pub fn remove_profile(uuid: Uuid) -> Vec<u8> {
    let mut data = vec![0x3d, 1];
    data.extend_from_slice(uuid.as_bytes());
    data
}
