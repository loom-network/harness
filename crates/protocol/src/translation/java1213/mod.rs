mod configuration;
mod login;
pub(super) mod metadata_indices;
mod play;

use super::{Encoding, Flow, Packet, Phase, java1215, packet_table::Tables};
use crate::packet::{Fields, varint};
use anyhow::{Result, bail, ensure};

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

pub(super) fn publish(phase: Phase, frame: &[u8]) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _) | (Encoding::Rewrite(id), "player_info" | "held_item_slot") => id,
        (Encoding::Rewrite(id), name) if java1215::retains_encoding(name) => id,
        _ => bail!(
            "Missing protocol 768 clientbound conversion for {}",
            packet.name
        ),
    };
    Ok(with_id(id, payload))
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _) | (Encoding::Rewrite(id), "window_click" | "set_creative_slot") => {
            id
        }
        (Encoding::Rewrite(id), "vehicle_move") => {
            ensure!(payload.len() == 32, "Invalid protocol 768 vehicle move");
            let mut frame = with_id(id, payload);
            frame.push(0);
            return Ok(frame);
        }
        _ => bail!(
            "Missing protocol 768 serverbound conversion for {}",
            packet.name
        ),
    };
    Ok(with_id(id, payload))
}

pub(super) fn legacy_packet(phase: Phase, frame: &[u8]) -> Result<Option<Vec<u8>>> {
    if !matches!(phase, Phase::Play) || frame.first() != Some(&0x22) {
        return Ok(None);
    }
    // Protocol 768 still selects an inventory slot. Later clients send a block or entity target.
    let payload = &frame[1..];
    let mut fields = Fields::new(payload);
    fields.int()?;
    fields.finish()?;
    Ok(Some(with_id(0x20, payload)))
}

fn with_id(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(payload.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(payload);
    output
}

#[test]
fn forwards_an_inventory_pick_to_the_legacy_backend() -> Result<()> {
    assert_eq!(legacy_packet(Phase::Play, &[0x22, 4])?, Some(vec![0x20, 4]));
    assert_eq!(legacy_packet(Phase::Play, &[0x23, 4])?, None);
    assert_eq!(legacy_packet(Phase::Configuration, &[0x22, 4])?, None);
    assert!(legacy_packet(Phase::Play, &[0x22, 4, 0]).is_err());
    Ok(())
}
