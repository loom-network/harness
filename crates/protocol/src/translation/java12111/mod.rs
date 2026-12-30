mod configuration;
pub(super) mod environment;
mod login;
pub(super) mod metadata_indices;
mod play;

use super::{Encoding, Flow, Packet, Phase, packet_table::Tables};
use crate::packet::{Fields, varint};
use anyhow::{Result, bail};

pub(super) const TIMELINE: &[&[u8]] = &[include_bytes!("../../../registries/774/timeline.bin")];
pub(super) const REGISTRIES: &[&[u8]] = &[
    include_bytes!("../../../registries/774/zombie_nautilus_variant.bin"),
    include_bytes!("../../../registries/774/test_environment.bin"),
    include_bytes!("../../../registries/774/test_instance.bin"),
];

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

pub(super) fn publish(phase: Phase, frame: Vec<u8>) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, &frame)?;
    let id = match (packet.encoding, packet.name) {
        (Encoding::Same(id), _) => id,
        (
            Encoding::Rewrite(id),
            "window_items"
            | "set_slot"
            | "craft_recipe_response"
            | "recipe_book_add"
            | "set_cursor_item"
            | "entity_equipment"
            | "set_player_inventory"
            | "advancements"
            | "declare_recipes"
            | "entity_metadata"
            | "world_particles",
        ) => id,
        _ => bail!("Missing protocol 774 conversion for {}", packet.name),
    };
    Ok(with_id(id, payload))
}

pub(super) fn read(phase: Phase, frame: Vec<u8>) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
    match (packet.encoding, packet.name) {
        (Encoding::Same(id), _)
        | (Encoding::Rewrite(id), "window_click" | "chat_command_signed" | "set_creative_slot") => {
            Ok(with_id(id, payload))
        }
        (Encoding::Rewrite(id), "enchant_item") => {
            let mut fields = Fields::new(payload);
            let mut output = vec![id];
            varint(fields.int()?, &mut output);
            varint(fields.byte()?.into(), &mut output);
            fields.finish()?;
            Ok(output)
        }
        _ => bail!("Missing protocol 773 conversion for {}", packet.name),
    }
}

fn with_id(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(payload.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(payload);
    output
}

pub(super) fn component_id(id: u8) -> u8 {
    id + match id {
        0..=4 => 0,
        5 => 1,
        6..=26 => 3,
        27..=33 => 4,
        34..=86 => 7,
        _ => 8,
    }
}
