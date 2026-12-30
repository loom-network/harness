mod clientbound;
mod java1218_clientbound;
mod java1218_serverbound;
mod serverbound;

use super::Flow;

type Range = (u16, u16, u16);

#[derive(Clone, Copy, Debug)]
pub enum Registry {
    Block,
    BlockState,
    Effect,
    Entity,
    Item,
    Particle,
    Sound,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Java1216,
    Java1218,
}

impl Target {
    /// Compose the legacy conversion with any registry changes on the newer edge.
    pub fn registry_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        match flow {
            Flow::Clientbound => {
                let modern = registry_id(registry, flow, id)?;
                self.edge_id(registry, flow, modern)
            }
            Flow::Serverbound => {
                let modern = self.edge_id(registry, flow, id)?;
                registry_id(registry, flow, modern)
            }
        }
    }

    fn edge_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        let ranges = match (self, registry, flow) {
            (Self::Java1218, Registry::Item, Flow::Clientbound) => java1218_clientbound::ITEMS,
            (Self::Java1218, Registry::Item, Flow::Serverbound) => java1218_serverbound::ITEMS,
            (Self::Java1218, Registry::Sound, Flow::Clientbound) => java1218_clientbound::SOUNDS,
            (Self::Java1218, Registry::Sound, Flow::Serverbound) => java1218_serverbound::SOUNDS,
            _ => return Some(id),
        };
        map(ranges, id)
    }
}

/// Maps a numeric ID by registry name, or by the block and its state properties.
pub fn registry_id(registry: Registry, flow: Flow, id: usize) -> Option<usize> {
    let ranges = match (registry, flow) {
        (Registry::Block, Flow::Clientbound) => clientbound::BLOCKS,
        (Registry::Block, Flow::Serverbound) => serverbound::BLOCKS,
        (Registry::BlockState, Flow::Clientbound) => clientbound::BLOCK_STATES,
        (Registry::BlockState, Flow::Serverbound) => serverbound::BLOCK_STATES,
        (Registry::Effect, Flow::Clientbound) => clientbound::EFFECTS,
        (Registry::Effect, Flow::Serverbound) => serverbound::EFFECTS,
        (Registry::Entity, Flow::Clientbound) => clientbound::ENTITIES,
        (Registry::Entity, Flow::Serverbound) => serverbound::ENTITIES,
        (Registry::Item, Flow::Clientbound) => clientbound::ITEMS,
        (Registry::Item, Flow::Serverbound) => serverbound::ITEMS,
        (Registry::Particle, Flow::Clientbound) => clientbound::PARTICLES,
        (Registry::Particle, Flow::Serverbound) => serverbound::PARTICLES,
        (Registry::Sound, Flow::Clientbound) => clientbound::SOUNDS,
        (Registry::Sound, Flow::Serverbound) => serverbound::SOUNDS,
    };
    map(ranges, id)
}

fn map(ranges: &[Range], id: usize) -> Option<usize> {
    let index = ranges.partition_point(|&(first, _, _)| usize::from(first) <= id);
    let &(first, last, target) = ranges.get(index.checked_sub(1)?)?;
    (id <= usize::from(last)).then(|| usize::from(target) + id - usize::from(first))
}
