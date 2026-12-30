mod configuration;
mod login;
pub(super) mod metadata_indices;
mod motion;
mod play;
pub(super) mod typed_item;

use super::{
    Encoding, Flow, Packet, Phase, Target, banner_tags::BannerTags, chat::ChatIndex, java261,
    java262, java263, java264, java12111, packet_table::Tables, world,
};
use crate::packet::{Fields, string, varint};
use anyhow::{Context, Result, bail};
use std::borrow::Cow;

const TABLES: Tables = Tables {
    login: [login::CLIENTBOUND, login::SERVERBOUND],
    configuration: [configuration::CLIENTBOUND, configuration::SERVERBOUND],
    play: [play::CLIENTBOUND, play::SERVERBOUND],
};

#[derive(Default)]
pub struct ClientboundState {
    dimension: Option<String>,
    encrypted: bool,
    banner_tags: BannerTags,
    chat_index: ChatIndex,
}

impl ClientboundState {
    pub fn new(encrypted: bool) -> Self {
        Self {
            encrypted,
            ..Self::default()
        }
    }

    pub fn reset_world(&mut self) {
        self.dimension = None;
        self.banner_tags = BannerTags::default();
        self.chat_index = ChatIndex::default();
    }

    /// Publishes a translated packet using the selected client's wire layout.
    pub fn publish<'a>(
        &mut self,
        target: Target,
        phase: Phase,
        frame: &'a [u8],
    ) -> Result<Cow<'a, [u8]>> {
        if target >= Target::Java1215
            && matches!(phase, Phase::Play)
            && frame.first() == Some(&0x3a)
        {
            let indexed = self.chat_index.add_to(frame)?;
            return Ok(Cow::Owned(
                self.publish_wire(target, phase, &indexed)?.into_owned(),
            ));
        }
        self.publish_wire(target, phase, frame)
    }

    fn publish_wire<'a>(
        &mut self,
        target: Target,
        phase: Phase,
        frame: &'a [u8],
    ) -> Result<Cow<'a, [u8]>> {
        if target <= Target::Java1215 {
            let mut output = super::java1215::publish(phase, frame)?;
            if target <= Target::Java1214 {
                output = super::java1214::publish(phase, &output)?;
            }
            if target == Target::Java1213 {
                output = super::java1213::publish(phase, &output)?;
            }
            return Ok(Cow::Owned(output));
        }
        if target < Target::Java1219 {
            return Ok(Cow::Borrowed(frame));
        }
        let (packet, payload) = TABLES.identify(phase, Flow::Clientbound, frame)?;
        let id = match packet.encoding {
            Encoding::Same(id) | Encoding::Rewrite(id) => id,
            Encoding::Unmapped => bail!("No protocol 773 packet for {}", packet.name),
        };
        if matches!(packet.name, "login" | "respawn") {
            let name = world::dimension(&mut Fields::new(payload), packet.name == "login")?;
            self.dimension = Some(name.to_owned());
        }
        let mut output = Vec::with_capacity(frame.len() + 32);
        varint(id.into(), &mut output);
        match packet.name {
            "spawn_entity" => motion::spawn(payload, &mut output)?,
            "entity_velocity" => motion::entity_velocity(payload, &mut output)?,
            "player_rotation" => {
                let mut fields = Fields::new(payload);
                for _ in 0..2 {
                    output.extend_from_slice(fields.take(4)?);
                    output.push(0);
                }
                fields.finish()?;
            }
            "spawn_position" => {
                let dimension = self
                    .dimension
                    .as_deref()
                    .context("Missing spawn dimension")?;
                string(dimension, &mut output);
                let mut fields = Fields::new(payload);
                output.extend_from_slice(fields.take(12)?);
                output.extend([0; 4]);
                fields.finish()?;
            }
            // The base translator already produced the target's slots and registry IDs.
            "window_items"
            | "set_slot"
            | "set_cursor_item"
            | "set_player_inventory"
            | "entity_equipment"
            | "entity_metadata"
            | "world_particles"
            | "advancements"
            | "recipe_book_add"
            | "declare_recipes"
            | "craft_recipe_response" => {
                output.extend_from_slice(payload);
            }
            // Nested types share the same encoding under their new schema names.
            "login" | "respawn" | "player_info" | "move_minecart" => {
                output.extend_from_slice(payload)
            }
            _ if matches!(packet.encoding, Encoding::Same(_)) => output.extend_from_slice(payload),
            _ => bail!("Missing protocol 773 conversion for {}", packet.name),
        }
        if target >= Target::Java12111 {
            output = java12111::publish(phase, output)?;
        }
        if target >= Target::Java261 {
            output = java261::publish(phase, output, self.dimension.as_deref())?;
            if matches!(phase, Phase::Configuration) {
                match packet.name {
                    "registry_data" => self.banner_tags.register(Fields::new(payload))?,
                    "tags" => {
                        output = self
                            .banner_tags
                            .fill_missing(Fields::new(payload), output[0])?
                    }
                    _ => {}
                }
            }
        }
        if target >= Target::Java262 {
            output = java262::publish(phase, output, self.encrypted)?;
        }
        if target >= Target::Java263 {
            output = java263::publish(phase, output)?;
        }
        if target >= Target::Java264 {
            output = java264::publish(phase, output)?;
        }
        Ok(Cow::Owned(output))
    }
}

impl Target {
    /// Handles older requests whose newer equivalents require different input from the client.
    pub fn read_legacy_packet(self, phase: Phase, frame: &[u8]) -> Result<Option<Vec<u8>>> {
        if self == Self::Java1213 {
            return super::java1213::legacy_packet(phase, frame);
        }
        Ok(None)
    }

    /// Normalizes a newer client packet before legacy commands and connection state see it.
    pub fn read_front(
        self,
        phase: Phase,
        frame: Vec<u8>,
        sneaking: bool,
    ) -> Result<Option<Vec<u8>>> {
        if self <= Self::Java1215 {
            let mut frame = frame;
            if self == Self::Java1213 {
                frame = super::java1213::read(phase, frame)?;
            }
            if self <= Self::Java1214 {
                frame = super::java1214::read(phase, frame)?;
            }
            return super::java1215::read(phase, frame);
        }
        if self < Self::Java1219 {
            return Ok(Some(frame));
        }
        let frame = if self >= Self::Java264 {
            let Some(frame) = java264::read(phase, frame)? else {
                return Ok(None);
            };
            frame
        } else {
            frame
        };
        let frame = if self >= Self::Java263 {
            let Some(frame) = java263::read(phase, frame)? else {
                return Ok(None);
            };
            frame
        } else {
            frame
        };
        let frame = if self >= Self::Java261 {
            let Some(frame) = java261::read(phase, frame, sneaking)? else {
                return Ok(None);
            };
            frame
        } else {
            frame
        };
        let frame = if self >= Self::Java12111 {
            java12111::read(phase, frame)?
        } else {
            frame
        };
        let (packet, payload) = TABLES.identify(phase, Flow::Serverbound, &frame)?;
        match packet.encoding {
            Encoding::Same(id) => {
                let mut output = Vec::with_capacity(frame.len());
                varint(id.into(), &mut output);
                output.extend_from_slice(payload);
                Ok(Some(output))
            }
            Encoding::Unmapped
                if matches!(
                    packet.name,
                    "accept_code_of_conduct" | "debug_subscription_request"
                ) =>
            {
                Ok(None)
            }
            _ => bail!("No protocol 772 conversion for {:?} {}", phase, packet.name),
        }
    }
}

#[test]
fn remaps_packet_ids_and_uses_the_current_spawn_dimension() -> Result<()> {
    let mut clientbound = ClientboundState::default();
    let target = Target::Java1219;
    let mut respawn = vec![0x4b, 1];
    string("minecraft:the_nether", &mut respawn);
    let remapped = clientbound.publish(target, Phase::Play, &respawn)?;
    assert_eq!(remapped.first(), Some(&0x50));

    let mut spawn = vec![0x5a];
    spawn.extend_from_slice(&[0; 8]);
    spawn.extend(90_f32.to_be_bytes());
    let converted = clientbound.publish(target, Phase::Play, &spawn)?;
    let mut fields = Fields::new(&converted);
    assert_eq!(fields.int()?, 0x5f);
    assert_eq!(fields.string(100)?, "minecraft:the_nether");
    assert_eq!(fields.take(8)?, [0; 8]);
    assert_eq!(fields.take(4)?, 90_f32.to_be_bytes());
    assert_eq!(fields.take(4)?, [0; 4]);
    fields.finish()?;
    assert_eq!(
        target.read_front(Phase::Play, vec![0x0f], false)?,
        Some(vec![0x0f])
    );
    Ok(())
}
