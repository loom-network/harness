//! Packet identities for translating a 1.21.6 client against a 1.21.1 backend.

mod chunk_sections;
mod configuration;
mod login;
mod play;
mod registries;
mod rewrite;

pub use chunk_sections::translate_chunk_sections;
pub use registries::{Registry, registry_id};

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
    let (packet, payload) = identify(phase, flow, frame)?;
    let (id, translated) = match packet.encoding {
        Encoding::Same(id) => (id, rewrite::same_layout(phase, flow, packet.name, payload)?),
        Encoding::Rewrite(id) => (id, rewrite::body(phase, flow, packet.name, payload)?),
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
