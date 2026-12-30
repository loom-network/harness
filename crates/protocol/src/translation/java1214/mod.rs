mod configuration;
mod login;
pub(super) mod metadata_indices;
mod play;

use super::{Encoding, Flow, Packet, Phase, java1215, packet_table::Tables};
use crate::packet::varint;
use anyhow::{Result, bail};

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

pub(super) fn publish(phase: Phase, frame: &[u8]) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _) | (Encoding::Rewrite(id), "player_chat") => id,
        (Encoding::Rewrite(id), name) if java1215::retains_encoding(name) => id,
        _ => bail!(
            "Missing protocol 769 clientbound conversion for {}",
            packet.name
        ),
    };
    Ok(with_id(id, payload))
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _)
        | (
            Encoding::Rewrite(id),
            "window_click" | "chat_message" | "chat_command_signed" | "set_creative_slot",
        ) => id,
        _ => bail!(
            "Missing protocol 769 serverbound conversion for {}",
            packet.name
        ),
    };
    Ok(with_id(id, payload))
}

fn with_id(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(payload.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(payload);
    output
}
