mod clientbound;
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
    let index = ranges.partition_point(|&(first, _, _)| usize::from(first) <= id);
    let &(first, last, target) = ranges.get(index.checked_sub(1)?)?;
    (id <= usize::from(last)).then(|| usize::from(target) + id - usize::from(first))
}
