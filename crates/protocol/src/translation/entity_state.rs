use super::{
    Flow, Registry, Target, java261, java262, java1213, java1214, java1215, java1219, java12111,
    metadata, metadata_indices,
};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;
use uuid::Uuid;

/// Entity types and the player's input state for one backend connection.
#[derive(Default)]
pub struct Entities {
    types: HashMap<usize, usize>,
    player: Option<u32>,
    sneaking: bool,
}

impl Entities {
    pub fn sneaking(&self) -> bool {
        self.sneaking
    }

    pub fn clientbound(&mut self, data: &[u8], target: Target) -> Result<Option<Vec<u8>>> {
        let mut fields = Fields::new(data);
        let action = fields.int()?;
        match action {
            0x01 => self.spawn(&mut fields, target).map(Some),
            0x02 => self.orb(&mut fields, target).map(Some),
            0x2b => {
                let id = u32::from_be_bytes(fields.take(4)?.try_into()?);
                self.types.insert(id as usize, 128);
                self.player = Some(id);
                Ok(None)
            }
            0x42 => {
                let count = fields.int()?;
                ensure!(count <= fields.rest().len(), "Invalid entity removal count");
                for _ in 0..count {
                    self.types.remove(&fields.int()?);
                }
                fields.finish()?;
                Ok(None)
            }
            0x47 => {
                self.types.retain(|id, _| Some(*id as u32) == self.player);
                self.sneaking = false;
                Ok(None)
            }
            0x58 => {
                let id = fields.int()?;
                let mut output = vec![0x5c];
                varint(id, &mut output);
                let indices = self.types.get(&id).map_or(&[][..], |&kind| match target {
                    Target::Java1213 => java1213::metadata_indices::indices(kind),
                    Target::Java1214 => java1214::metadata_indices::indices(kind),
                    Target::Java1215 => java1215::metadata_indices::indices(kind),
                    Target::Java1219 => java1219::metadata_indices::indices(kind),
                    Target::Java12111 => java12111::metadata_indices::indices(kind),
                    Target::Java261 => java261::metadata_indices::indices(kind),
                    target if target >= Target::Java262 => java262::metadata_indices(kind),
                    _ => metadata_indices::indices(kind),
                });
                metadata::values(&mut fields, indices, &mut output, target)?;
                fields.finish()?;
                Ok(Some(output))
            }
            0x70 => teleport(&mut fields).map(Some),
            _ => Ok(None),
        }
    }

    pub fn input(&mut self, payload: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut fields = Fields::new(payload);
        let sneak = fields.byte()? & 0x20 != 0;
        fields.finish()?;
        let Some(player) = self.player else {
            return Ok(None);
        };
        if self.sneaking == sneak {
            return Ok(None);
        }
        self.sneaking = sneak;
        let mut packet = vec![0x25];
        varint(player as usize, &mut packet);
        packet.extend([u8::from(!sneak), 0]);
        Ok(Some(packet))
    }

    fn spawn(&mut self, fields: &mut Fields<'_>, target: Target) -> Result<Vec<u8>> {
        let id = fields.int()?;
        let uuid = fields.take(16)?;
        let legacy = fields.int()?;
        let kind = target
            .clientbound_entity(legacy)
            .context("Unknown legacy entity type")?;
        let mut output = vec![1];
        varint(id, &mut output);
        output.extend_from_slice(uuid);
        varint(kind, &mut output);
        output.extend_from_slice(fields.take(27)?);
        let object_data = fields.int()?;
        let mapped = if legacy == 40 {
            target
                .registry_id(Registry::BlockState, Flow::Clientbound, object_data)
                .context("Unknown falling block state")?
        } else {
            object_data
        };
        varint(mapped, &mut output);
        output.extend_from_slice(fields.take(6)?);
        fields.finish()?;
        self.types.insert(id, legacy);
        Ok(output)
    }

    fn orb(&mut self, fields: &mut Fields<'_>, target: Target) -> Result<Vec<u8>> {
        let id = fields.int()?;
        let position = fields.take(24)?;
        let value = u16::from_be_bytes(fields.take(2)?.try_into()?);
        fields.finish()?;
        let kind = target
            .registry_id(Registry::Entity, Flow::Clientbound, 38)
            .context("Missing experience orb type")?;
        let mut output = vec![1];
        varint(id, &mut output);
        output.extend_from_slice(Uuid::new_v4().as_bytes());
        varint(kind, &mut output);
        output.extend_from_slice(position);
        output.extend([0; 3]);
        varint(value.into(), &mut output);
        output.extend([0; 6]);
        self.types.insert(id, 38);
        Ok(output)
    }
}

fn teleport(fields: &mut Fields<'_>) -> Result<Vec<u8>> {
    let mut output = vec![0x1f];
    varint(fields.int()?, &mut output);
    output.extend_from_slice(fields.take(24)?);
    output.extend([0; 24]);
    for _ in 0..2 {
        let degrees = f32::from(fields.byte()? as i8) * (360.0 / 256.0);
        output.extend(degrees.to_be_bytes());
    }
    output.push(fields.byte()?);
    fields.finish()?;
    Ok(output)
}

#[test]
fn keeps_cube_size_after_the_new_age_fields() -> Result<()> {
    let mut entities = Entities::default();
    let packet = &[0x58, 1, 16, 1, 2, 255];
    for kind in [67, 93] {
        entities.types.insert(1, kind);
        assert_eq!(
            entities.clientbound(packet, Target::Java261)?.as_deref(),
            Some(&[0x5c, 1, 16, 1, 2, 255][..])
        );
        assert_eq!(
            entities.clientbound(packet, Target::Java262)?.as_deref(),
            Some(&[0x5c, 1, 18, 1, 2, 255][..])
        );
    }
    Ok(())
}
