mod configuration;
mod interaction;
mod login;
pub(super) mod metadata_indices;
mod play;

use super::{Encoding, Flow, Packet, Phase, packet_table::Tables};
use crate::packet::{Fields, varint};
use anyhow::{Result, bail, ensure};

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

pub(super) const REGISTRIES: &[&[u8]] = &[
    include_bytes!("../../../registries/775/timeline.bin"),
    include_bytes!("../../../registries/775/world_clock.bin"),
    include_bytes!("../../../registries/775/pig_sound_variant.bin"),
    include_bytes!("../../../registries/775/cow_sound_variant.bin"),
    include_bytes!("../../../registries/775/chicken_sound_variant.bin"),
    include_bytes!("../../../registries/775/cat_sound_variant.bin"),
    include_bytes!("../../../registries/775/frog_variant.bin"),
    include_bytes!("../../../registries/775/cat_variant.bin"),
    include_bytes!("../../../registries/775/pig_variant.bin"),
    include_bytes!("../../../registries/775/cow_variant.bin"),
    include_bytes!("../../../registries/775/chicken_variant.bin"),
    include_bytes!("../../../registries/775/wolf_sound_variant.bin"),
];

pub(super) fn publish(phase: Phase, frame: Vec<u8>, dimension: Option<&str>) -> Result<Vec<u8>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, &frame)?;
    match (packet.encoding, packet.name) {
        (Encoding::Rewrite(id), "update_time") => world_time(id, payload, dimension),
        (Encoding::Same(id), _)
        | (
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
            | "world_particles"
            | "open_book",
        ) => Ok(with_id(id, payload)),
        _ => bail!("Missing protocol 775 conversion for {}", packet.name),
    }
}

pub(super) fn read(phase: Phase, frame: Vec<u8>, sneaking: bool) -> Result<Option<Vec<u8>>> {
    let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
    let frame = match (packet.encoding, packet.name) {
        (Encoding::Unmapped, "attack") => interaction::attack(payload, sneaking)?,
        (Encoding::Rewrite(id), "use_entity") => interaction::interact(id, payload)?,
        (Encoding::Rewrite(id), "enchant_item") => {
            let mut fields = Fields::new(payload);
            let mut output = vec![id];
            varint(fields.int()?, &mut output);
            output.push(u8::try_from(fields.int()?)?);
            fields.finish()?;
            output
        }
        (Encoding::Rewrite(_), "client_command") if payload == [2] => return Ok(None),
        (Encoding::Unmapped, "set_game_rule" | "spectate_entity") => return Ok(None),
        (Encoding::Same(id), _)
        | (
            Encoding::Rewrite(id),
            "window_click"
            | "client_command"
            | "block_place"
            | "use_item"
            | "arm_animation"
            | "set_creative_slot"
            | "chat_command_signed",
        ) => with_id(id, payload),
        _ => bail!("Missing protocol 774 conversion for {}", packet.name),
    };
    Ok(Some(frame))
}

fn world_time(id: u8, payload: &[u8], dimension: Option<&str>) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let mut output = vec![id];
    output.extend_from_slice(fields.take(8)?);
    let ticks = u64::from_be_bytes(fields.take(8)?.try_into()?);
    let moving = fields.byte()?;
    ensure!(moving <= 1, "Invalid daylight cycle flag");
    fields.finish()?;
    if dimension == Some("minecraft:the_nether") {
        output.push(0);
    } else {
        output.extend([1, u8::from(dimension == Some("minecraft:the_end"))]);
        let mut ticks = ticks;
        while ticks >= 128 {
            output.push((ticks as u8) | 128);
            ticks >>= 7;
        }
        output.push(ticks as u8);
        output.extend([0; 4]);
        output.extend(f32::from(moving).to_be_bytes());
    }
    Ok(output)
}

fn with_id(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(payload.len() + 2);
    varint(id.into(), &mut output);
    output.extend_from_slice(payload);
    output
}

pub(super) fn component_id(id: u8) -> u8 {
    id + match id {
        0..=40 => 0,
        41 => 1,
        42..=91 => 2,
        92 => 3,
        93 => 4,
        94..=100 => 5,
        _ => 6,
    }
}

#[test]
fn publishes_the_active_clock_and_preserves_the_daylight_cycle() -> Result<()> {
    let mut legacy = 1200_i64.to_be_bytes().to_vec();
    legacy.extend(24000_i64.to_be_bytes());
    legacy.push(1);
    let frame = world_time(0x71, &legacy, Some("minecraft:overworld"))?;
    let mut fields = Fields::new(&frame);
    assert_eq!(fields.int()?, 0x71);
    assert_eq!(fields.take(8)?, 1200_i64.to_be_bytes());
    assert_eq!(fields.take(2)?, [1, 0]);
    assert_eq!(fields.int()?, 24000);
    assert_eq!(fields.take(4)?, [0; 4]);
    assert_eq!(fields.take(4)?, 1.0_f32.to_be_bytes());
    fields.finish()?;
    let nether = world_time(0x71, &legacy, Some("minecraft:the_nether"))?;
    assert_eq!(&nether[9..], &[0]);
    Ok(())
}
