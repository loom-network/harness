mod configuration;
mod login;
pub(super) mod metadata_indices;
mod play;

use super::{Encoding, Flow, Packet, Phase, packet_table::Tables};
use crate::packet::varint;
use anyhow::{Result, bail};

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

pub(super) fn publish(phase: Phase, frame: &[u8]) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, frame)?;
    let id = match packet.encoding {
        Encoding::Same(id) => id,
        // The backend reader already emitted the destination registry IDs and slot data.
        Encoding::Rewrite(id) if retains_encoding(packet.name) => id,
        _ => bail!(
            "Missing protocol 770 clientbound conversion for {}",
            packet.name
        ),
    };
    Ok(with_id(id, payload))
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Option<Vec<u8>>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _) => id,
        (Encoding::Rewrite(id), "entity_action" | "set_difficulty") => id,
        (Encoding::Unmapped, "custom_report_details" | "server_links") => return Ok(None),
        _ => bail!(
            "Missing protocol 770 serverbound conversion for {}",
            packet.name
        ),
    };
    Ok(Some(with_id(id, payload)))
}

pub(super) fn retains_encoding(name: &str) -> bool {
    matches!(
        name,
        "difficulty"
            | "declare_commands"
            | "window_items"
            | "set_slot"
            | "map_chunk"
            | "world_particles"
            | "craft_recipe_response"
            | "recipe_book_add"
            | "recipe_book_settings"
            | "set_cursor_item"
            | "entity_metadata"
            | "entity_equipment"
            | "set_player_inventory"
            | "entity_update_attributes"
            | "teams"
            | "entity_sound_effect"
            | "sound_effect"
            | "advancements"
            | "declare_recipes"
    )
}

fn with_id(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(payload.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(payload);
    output
}
