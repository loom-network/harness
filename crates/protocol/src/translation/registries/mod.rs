mod clientbound;
mod java12111_clientbound;
mod java12111_serverbound;
mod java1218_clientbound;
mod java1218_serverbound;
mod java1219_clientbound;
mod java1219_serverbound;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    #[default]
    Java1216,
    Java1218,
    Java1219,
    Java12111,
}

impl Target {
    pub(super) fn clientbound_entity(self, legacy: usize) -> Option<usize> {
        // Boat models split into distinct entity types. Potion throws use the splash type.
        let base = match legacy {
            10 => 85,
            17 => 86,
            82 => 100,
            _ => return self.registry_id(Registry::Entity, Flow::Clientbound, legacy),
        };
        let id = self.java1219_id(Registry::Entity, Flow::Clientbound, base)?;
        self.java12111_id(Registry::Entity, Flow::Clientbound, id)
    }

    /// Compose the legacy conversion with any registry changes on the newer edge.
    pub fn registry_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        match flow {
            Flow::Clientbound => {
                let modern = registry_id(registry, flow, id)?;
                let modern = self.java1218_id(registry, flow, modern)?;
                let modern = self.java1219_id(registry, flow, modern)?;
                self.java12111_id(registry, flow, modern)
            }
            Flow::Serverbound => {
                let modern = self.java12111_id(registry, flow, id)?;
                let modern = self.java1219_id(registry, flow, modern)?;
                let modern = self.java1218_id(registry, flow, modern)?;
                registry_id(registry, flow, modern)
            }
        }
    }

    fn java1218_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self == Self::Java1216 {
            return Some(id);
        }
        let ranges = match (registry, flow) {
            (Registry::Item, Flow::Clientbound) => java1218_clientbound::ITEMS,
            (Registry::Item, Flow::Serverbound) => java1218_serverbound::ITEMS,
            (Registry::Sound, Flow::Clientbound) => java1218_clientbound::SOUNDS,
            (Registry::Sound, Flow::Serverbound) => java1218_serverbound::SOUNDS,
            _ => return Some(id),
        };
        map(ranges, id)
    }

    fn java1219_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self < Self::Java1219 {
            return Some(id);
        }
        use java1219_clientbound as clientbound;
        use java1219_serverbound as serverbound;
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

    fn java12111_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self < Self::Java12111 {
            return Some(id);
        }
        use java12111_clientbound as clientbound;
        use java12111_serverbound as serverbound;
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
