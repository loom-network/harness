use super::presentation;
use super::{
    Flow, Phase, Registry, Target, chat, chunk_sections, commands, container_click, entity,
    inventory, particles, registry_packets, tags, world,
};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail, ensure};
use std::borrow::Cow;

pub(super) fn same_layout<'a>(
    phase: Phase,
    flow: Flow,
    name: &str,
    payload: &'a [u8],
    target: Target,
) -> Result<Cow<'a, [u8]>> {
    let (size, registry) = match (phase, flow, name) {
        (Phase::Configuration, Flow::Clientbound, "registry_data") => {
            return Ok(registry_packets::rewrite(payload, target)?
                .map_or(Cow::Borrowed(payload), Cow::Owned));
        }
        (Phase::Configuration | Phase::Play, Flow::Clientbound, "tags") => {
            return Ok(tags::rewrite(payload, target)?.map_or(Cow::Borrowed(payload), Cow::Owned));
        }
        (Phase::Play, Flow::Clientbound, "update_light") if target >= Target::Java263 => {
            return world::light_update(payload).map(Cow::Owned);
        }
        (Phase::Play, Flow::Clientbound, "chunk_biomes") if target >= Target::Java264 => {
            return chunk_sections::biomes::packet(payload).map(Cow::Owned);
        }
        (Phase::Play, Flow::Clientbound, "block_change") => (8, Registry::BlockState),
        (Phase::Play, Flow::Clientbound, "block_action") => (10, Registry::Block),
        _ => return Ok(Cow::Borrowed(payload)),
    };
    let mut fields = Fields::new(payload);
    let position = fields.take(size)?;
    let id = fields.int()?;
    fields.finish()?;
    let translated = target
        .registry_id(registry, flow, id)
        .context("Unknown backend block ID")?;
    let mut output = position.to_vec();
    varint(translated, &mut output);
    Ok(Cow::Owned(output))
}

pub(super) fn body<'a>(
    phase: Phase,
    flow: Flow,
    name: &str,
    payload: &'a [u8],
    target: Target,
) -> Result<Cow<'a, [u8]>> {
    match (phase, flow, name) {
        (Phase::Login, Flow::Clientbound, "success") => {
            let mut fields = Fields::new(payload);
            fields.take(16)?;
            fields.string(64)?;
            let properties = fields.int()?;
            ensure!(properties <= 64, "Too many profile properties");
            for _ in 0..properties {
                fields.string(128)?;
                fields.string(32767)?;
                let signed = fields.byte()?;
                ensure!(signed <= 1, "Invalid profile signature flag");
                if signed == 1 {
                    fields.string(32767)?;
                }
            }
            ensure!(fields.byte()? <= 1, "Invalid login flag");
            fields.finish()?;
            Ok(Cow::Borrowed(&payload[..payload.len() - 1]))
        }
        (Phase::Configuration | Phase::Play, Flow::Serverbound, "settings") => {
            let mut fields = Fields::new(payload);
            fields.string(64)?;
            fields.byte()?;
            fields.int()?;
            fields.take(2)?;
            fields.int()?;
            fields.take(2)?;
            let compatible_len = payload.len() - fields.rest().len();
            ensure!(fields.int()? <= 2, "Invalid particle setting");
            fields.finish()?;
            Ok(Cow::Borrowed(&payload[..compatible_len]))
        }
        (Phase::Play, Flow::Serverbound, "position") => movement(payload, 25),
        (Phase::Play, Flow::Serverbound, "position_look") => movement(payload, 33),
        (Phase::Play, Flow::Serverbound, "look") => movement(payload, 9),
        (Phase::Play, Flow::Serverbound, "flying") => movement(payload, 1),
        (Phase::Play, Flow::Serverbound, "chat_message" | "chat_command_signed") => {
            chat::serverbound(payload, target, name == "chat_command_signed").map(Cow::Borrowed)
        }
        (Phase::Play, Flow::Serverbound, "vehicle_move") => {
            ensure!(
                payload.len() == 33 && payload[32] <= 1,
                "Invalid vehicle move"
            );
            Ok(Cow::Borrowed(&payload[..32]))
        }
        (Phase::Play, Flow::Serverbound, "set_difficulty") => {
            let mut fields = Fields::new(payload);
            let difficulty = fields.int()?;
            fields.finish()?;
            ensure!(difficulty <= 3, "Invalid difficulty");
            Ok(Cow::Owned(vec![difficulty as u8]))
        }
        (Phase::Play, Flow::Serverbound, "entity_action") => {
            let mut fields = Fields::new(payload);
            let mut output = Vec::with_capacity(payload.len());
            varint(fields.int()?, &mut output);
            let action = fields.int()?;
            if target <= Target::Java1215 {
                ensure!(action <= 8, "Invalid legacy player action");
                fields.int()?;
                fields.finish()?;
                return Ok(Cow::Borrowed(payload));
            }
            ensure!(action <= 6, "Invalid 1.21.6 player action");
            varint(action + 2, &mut output);
            varint(fields.int()?, &mut output);
            fields.finish()?;
            Ok(Cow::Owned(output))
        }
        (Phase::Play, Flow::Clientbound, "difficulty") => {
            ensure!(
                payload.len() == 2 && payload[0] <= 3 && payload[1] <= 1,
                "Invalid difficulty"
            );
            Ok(Cow::Borrowed(payload))
        }
        (Phase::Play, Flow::Clientbound, "held_item_slot") => {
            ensure!(payload.len() == 1 && payload[0] <= 8, "Invalid hotbar slot");
            Ok(Cow::Borrowed(payload))
        }
        (Phase::Play, Flow::Clientbound, "player_info") => {
            ensure!(
                payload.first().is_some_and(|flags| flags & 0xc0 == 0),
                "Invalid player list flags"
            );
            Ok(Cow::Borrowed(payload))
        }
        (Phase::Play, Flow::Clientbound, "update_time") => world_time(payload),
        (Phase::Play, Flow::Clientbound, "login") => world::spawn(payload, true).map(Cow::Owned),
        (Phase::Play, Flow::Clientbound, "respawn") => world::spawn(payload, false).map(Cow::Owned),
        (Phase::Play, Flow::Clientbound, "position") => world::position(payload).map(Cow::Owned),
        (Phase::Play, Flow::Clientbound, "map_chunk") => {
            world::chunk(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "world_particles") => {
            particles::world(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "entity_update_attributes") => {
            entity::attributes(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "advancements") => {
            presentation::advancements(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "player_chat") => Ok(Cow::Borrowed(payload)),
        (Phase::Play, Flow::Clientbound, "teams") if target < Target::Java1215 => {
            Ok(Cow::Borrowed(payload))
        }
        (Phase::Play, Flow::Clientbound, "teams") => presentation::team(payload).map(Cow::Owned),
        (Phase::Play, Flow::Clientbound, "declare_commands") => {
            commands::rewrite(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "window_items") => {
            inventory::window_items(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "entity_equipment") => {
            inventory::equipment(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Clientbound, "sound_effect" | "entity_sound_effect") => {
            sound(payload, target)
        }
        (
            Phase::Play,
            Flow::Clientbound,
            "close_window" | "craft_progress_bar" | "open_horse_window",
        ) => clientbound_container(payload).map(Cow::Owned),
        (Phase::Play, Flow::Serverbound, "close_window") => {
            let mut fields = Fields::new(payload);
            let window = u8::try_from(fields.int()?)?;
            fields.finish()?;
            Ok(Cow::Owned(vec![window]))
        }
        (Phase::Play, Flow::Serverbound, "window_click") => {
            container_click::rewrite(payload, target).map(Cow::Owned)
        }
        (Phase::Play, Flow::Serverbound, "enchant_item") => {
            let mut fields = Fields::new(payload);
            let mut output = vec![u8::try_from(fields.int()?)?];
            varint(fields.int()?, &mut output);
            fields.finish()?;
            Ok(Cow::Owned(output))
        }
        (Phase::Play, Flow::Serverbound, "block_place") => place_block(payload).map(Cow::Owned),
        _ => bail!("Missing {phase:?} {flow:?} conversion for {name}"),
    }
}

fn place_block(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    ensure!(fields.int()? <= 1, "Invalid placement hand");
    fields.take(8)?;
    ensure!(fields.int()? <= 5, "Invalid placement face");
    fields.take(12)?;
    ensure!(fields.byte()? <= 1, "Invalid inside-block flag");
    let compatible = payload.len() - fields.rest().len();
    ensure!(fields.byte()? <= 1, "Invalid world-border flag");
    let sequence = fields.int()?;
    fields.finish()?;
    let mut output = payload[..compatible].to_vec();
    varint(sequence, &mut output);
    Ok(output)
}

fn sound(payload: &[u8], target: Target) -> Result<Cow<'_, [u8]>> {
    let mut fields = Fields::new(payload);
    let id = fields.int()?;
    if id == 0 {
        return Ok(Cow::Borrowed(payload)); // An inline identifier is already version independent.
    }
    let mapped = target
        .registry_id(Registry::Sound, Flow::Clientbound, id)
        .context("Unknown backend sound ID")?;
    let mut output = Vec::with_capacity(payload.len() + 1);
    varint(mapped, &mut output);
    output.extend_from_slice(fields.rest());
    Ok(Cow::Owned(output))
}

fn clientbound_container(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = Vec::with_capacity(payload.len() + 1);
    varint(fields.byte()?.into(), &mut output);
    output.extend_from_slice(fields.rest());
    Ok(output)
}

fn movement(payload: &[u8], size: usize) -> Result<Cow<'_, [u8]>> {
    ensure!(payload.len() == size, "Invalid movement size");
    let mut legacy = payload.to_vec();
    legacy[size - 1] &= 1;
    Ok(Cow::Owned(legacy))
}

fn world_time(payload: &[u8]) -> Result<Cow<'_, [u8]>> {
    let mut fields = Fields::new(payload);
    let age = fields.take(8)?;
    let time = i64::from_be_bytes(fields.take(8)?.try_into()?);
    fields.finish()?;
    let day_time = time
        .checked_abs()
        .ok_or_else(|| anyhow::anyhow!("Invalid world time"))?;
    let mut modern = Vec::with_capacity(17);
    modern.extend_from_slice(age);
    modern.extend_from_slice(&day_time.to_be_bytes());
    modern.push(u8::from(time >= 0));
    Ok(Cow::Owned(modern))
}
