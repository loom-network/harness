//! Packet translation for newer Java clients on 1.21.1 backends.

mod banner_tags;
mod chat;
mod chunk_sections;
mod commands;
mod configuration;
mod container_click;
mod entity;
mod entity_state;
mod inventory;
mod item_components;
mod java12111;
mod java1213;
mod java1214;
mod java1215;
mod java1219;
mod java261;
mod java262;
mod java263;
mod java264;
mod login;
mod metadata;
mod metadata_indices;
mod nbt;
mod packet_table;
mod particles;
mod play;
mod presentation;
mod recipes;
mod registries;
mod registry_nbt;
mod registry_packets;
mod rewrite;
mod tags;
mod virtual_window;
mod world;

pub use chunk_sections::translate_chunk_sections;
pub use container_click::player_inventory_resync;
pub use entity_state::Entities;
pub use java1219::ClientboundState;
pub use recipes::Book as RecipeBook;
pub use registries::{Registry, Target, registry_id};
pub use registry_packets::supplemental_registries;
pub use virtual_window::{VIRTUAL_WINDOW_IDS, virtual_window_click};

use crate::packet::varint;
use anyhow::{Result, bail};
use packet_table::Tables;

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

#[derive(Clone, Copy, Debug)]
pub enum Phase {
    Login,
    Configuration,
    Play,
}

#[derive(Clone, Copy, Debug)]
pub enum Flow {
    Clientbound,
    Serverbound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// Identical field layouts. Registry references may still need translation.
    Same(u8),
    Rewrite(u8),
    Unmapped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub name: &'static str,
    pub encoding: Encoding,
}

pub fn identify(phase: Phase, flow: Flow, frame: &[u8]) -> Result<(Packet, &[u8])> {
    TABLES.identify(phase, flow, frame)
}

pub fn translate(phase: Phase, flow: Flow, frame: &[u8]) -> Result<Option<Vec<u8>>> {
    Target::Java1216.translate(phase, flow, frame)
}

impl Target {
    pub fn translate(self, phase: Phase, flow: Flow, frame: &[u8]) -> Result<Option<Vec<u8>>> {
        let (packet, payload) = identify(phase, flow, frame)?;
        self.translate_identified(phase, flow, packet, payload)
    }

    pub fn translate_identified(
        self,
        phase: Phase,
        flow: Flow,
        packet: Packet,
        payload: &[u8],
    ) -> Result<Option<Vec<u8>>> {
        translate_identified(self, phase, flow, packet, payload)
    }
}

fn translate_identified(
    target: Target,
    phase: Phase,
    flow: Flow,
    packet: Packet,
    payload: &[u8],
) -> Result<Option<Vec<u8>>> {
    if matches!(
        (phase, flow, packet.name),
        (Phase::Play, Flow::Clientbound, "tile_entity_data")
    ) && let Encoding::Same(id) = packet.encoding
    {
        return world::block_entity(payload, target, id);
    }
    if matches!(
        (phase, flow, packet.name),
        (Phase::Play, Flow::Clientbound, "set_slot")
    ) && let Encoding::Rewrite(id) = packet.encoding
    {
        let (packet_id, data) = inventory::window_slot(payload, id, target)?;
        let mut output = vec![packet_id];
        output.extend(data);
        return Ok(Some(output));
    }
    if matches!(
        (phase, flow, packet.name),
        (Phase::Play, Flow::Serverbound, "set_creative_slot")
    ) && let Encoding::Rewrite(id) = packet.encoding
    {
        return item_components::creative::rewrite(id, payload, target);
    }
    let (id, translated) = match packet.encoding {
        Encoding::Same(id) => (
            id,
            rewrite::same_layout(phase, flow, packet.name, payload, target)?,
        ),
        Encoding::Rewrite(id) => (
            id,
            rewrite::body(phase, flow, packet.name, payload, target)?,
        ),
        Encoding::Unmapped
            if matches!(flow, Flow::Serverbound)
                && matches!(packet.name, "tick_end" | "player_loaded") =>
        {
            return Ok(None);
        }
        Encoding::Unmapped => bail!("No equivalent for {phase:?} {flow:?} {}", packet.name),
    };
    let mut output = Vec::with_capacity(translated.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(&translated);
    Ok(Some(output))
}

#[cfg(test)]
mod tests;
