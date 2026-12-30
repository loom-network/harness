//! Packet identities for translating a 1.21.6 client against a 1.21.1 backend.

mod chunk_sections;
mod commands;
mod configuration;
mod entity;
mod entity_state;
mod inventory;
mod item_components;
mod java1219;
mod login;
mod metadata;
mod metadata_indices;
mod nbt;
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
pub use entity_state::Entities;
pub use java1219::ClientboundState;
pub use recipes::Book as RecipeBook;
pub use registries::{Registry, Target, registry_id};
pub use registry_packets::supplemental_registries;
pub use virtual_window::{VIRTUAL_WINDOW_IDS, virtual_window_click};

use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail};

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
    let mut fields = Fields::new(frame);
    let id = fields.int()?;
    let table = match (phase, flow) {
        (Phase::Login, Flow::Clientbound) => login::CLIENTBOUND,
        (Phase::Login, Flow::Serverbound) => login::SERVERBOUND,
        (Phase::Configuration, Flow::Clientbound) => configuration::CLIENTBOUND,
        (Phase::Configuration, Flow::Serverbound) => configuration::SERVERBOUND,
        (Phase::Play, Flow::Clientbound) => play::CLIENTBOUND,
        (Phase::Play, Flow::Serverbound) => play::SERVERBOUND,
    };
    let &packet = table
        .get(id)
        .with_context(|| format!("Unknown {phase:?} {flow:?} packet {id:#x}"))?;
    Ok((packet, fields.rest()))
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
        (Phase::Play, Flow::Clientbound, "set_slot")
    ) && let Encoding::Rewrite(id) = packet.encoding
    {
        let (packet_id, data) = inventory::window_slot(payload, id, target)?;
        let mut output = vec![packet_id];
        output.extend(data);
        return Ok(Some(output));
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
