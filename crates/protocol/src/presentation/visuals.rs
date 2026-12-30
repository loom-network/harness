use super::component;
use crate::{
    packet::{string, varint},
    registry,
};
use anyhow::{Result, ensure};
use harness_ui::{Effect, Text};

fn text(id: u8, value: &Text) -> Result<Vec<u8>> {
    let mut packet = vec![id];
    component(value, &mut packet)?;
    Ok(packet)
}

fn sound_name(name: &str) -> Result<String> {
    ensure!(
        !name.is_empty()
            && name.len() <= 128
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-./:".contains(&c)),
        "Invalid sound key"
    );
    Ok(if name.contains(':') {
        name.into()
    } else {
        format!("minecraft:{name}")
    })
}

pub fn visual(effect: &Effect, existing_bar: bool) -> Result<Vec<Vec<u8>>> {
    let mut packets = Vec::new();
    match effect {
        Effect::Chat { text: value } => {
            let mut packet = text(0x6c, value)?;
            packet.push(0);
            packets.push(packet);
        }
        Effect::ActionBar { text: value } => packets.push(text(0x4c, value)?),
        Effect::Title {
            title,
            subtitle,
            fade_in,
            stay,
            fade_out,
        } => {
            let mut timing = vec![0x66];
            for ticks in [fade_in, stay, fade_out] {
                timing.extend_from_slice(&i32::from(*ticks).to_be_bytes());
            }
            packets.push(timing);
            packets.push(text(0x63, subtitle)?);
            packets.push(text(0x65, title)?);
        }
        Effect::ClearTitle => packets.push(vec![0x0f, 1]),
        Effect::Tab { header, footer } => {
            let mut packet = text(0x6d, header)?;
            component(footer, &mut packet)?;
            packets.push(packet);
        }
        Effect::BossBar {
            id,
            title,
            progress,
            color,
            divisions,
        } => {
            ensure!(
                (0.0..=1.0).contains(progress) && *color <= 6 && *divisions <= 4,
                "Invalid boss bar"
            );
            let mut packet = vec![0x0a];
            packet.extend_from_slice(id.as_bytes());
            if existing_bar {
                for action in [2, 3, 4] {
                    let mut change = packet.clone();
                    change.push(action);
                    match action {
                        2 => change.extend_from_slice(&progress.to_be_bytes()),
                        3 => component(title, &mut change)?,
                        _ => change.extend([*color, *divisions]),
                    }
                    packets.push(change);
                }
            } else {
                packet.push(0);
                component(title, &mut packet)?;
                packet.extend_from_slice(&progress.to_be_bytes());
                packet.extend([*color, *divisions, 0]);
                packets.push(packet);
            }
        }
        Effect::RemoveBossBar { id } => {
            let mut packet = vec![0x0a];
            packet.extend_from_slice(id.as_bytes());
            packet.push(1);
            packets.push(packet);
        }
        Effect::Sound {
            name,
            position,
            volume,
            pitch,
        } => {
            ensure!(
                (0.0..=4.0).contains(volume) && (0.01..=4.0).contains(pitch),
                "Invalid audio"
            );
            let mut packet = vec![0x68, 0];
            string(&sound_name(name)?, &mut packet);
            packet.extend([0, 0]);
            for coordinate in position.unwrap_or([0.0; 3]) {
                ensure!(coordinate.abs() <= 30_000_000.0, "Invalid sound position");
                packet.extend_from_slice(&((coordinate * 8.0) as i32).to_be_bytes());
            }
            packet.extend_from_slice(&volume.to_be_bytes());
            packet.extend_from_slice(&pitch.to_be_bytes());
            packet.extend_from_slice(&0_i64.to_be_bytes());
            packets.push(packet);
        }
        Effect::StopSound { name } => {
            let mut packet = vec![0x6a, 2];
            string(&sound_name(name)?, &mut packet);
            packets.push(packet);
        }
        Effect::Particle {
            name,
            position,
            spread,
            speed,
            count,
        } => {
            ensure!(
                *count <= 512 && speed.abs() <= 4.0,
                "Invalid particle count or speed"
            );
            ensure!(
                matches!(
                    name.as_str(),
                    "flame"
                        | "heart"
                        | "cloud"
                        | "end_rod"
                        | "smoke"
                        | "soul"
                        | "crit"
                        | "happy_villager"
                        | "enchant"
                        | "firework"
                        | "portal"
                ),
                "Particle requires a separate payload"
            );
            let mut packet = vec![0x29, 0];
            for value in position {
                ensure!(value.abs() <= 30_000_000.0, "Invalid particle position");
                packet.extend_from_slice(&value.to_be_bytes());
            }
            for value in spread {
                ensure!(value.abs() <= 64.0, "Invalid particle spread");
                packet.extend_from_slice(&value.to_be_bytes());
            }
            packet.extend_from_slice(&speed.to_be_bytes());
            packet.extend_from_slice(&i32::from(*count).to_be_bytes());
            varint(registry::particle(name)?, &mut packet);
            packets.push(packet);
        }
        Effect::ScreenEffect { .. }
        | Effect::Team { .. }
        | Effect::RemoveTeam { .. }
        | Effect::Display { .. }
        | Effect::HideDisplay { .. }
        | Effect::Sidebar { .. }
        | Effect::ClearSidebar
        | Effect::Map { .. }
        | Effect::Pack { .. }
        | Effect::RemovePack { .. }
        | Effect::Menu { .. }
        | Effect::Close
        | Effect::Form { .. }
        | Effect::CancelForm => {}
    }
    Ok(packets)
}
