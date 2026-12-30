mod clientbound;
mod java12111_clientbound;
mod java12111_serverbound;
mod java1213_clientbound;
mod java1213_serverbound;
mod java1214_clientbound;
mod java1214_serverbound;
mod java1215_clientbound;
mod java1215_serverbound;
mod java1218_clientbound;
mod java1218_serverbound;
mod java1219_clientbound;
mod java1219_serverbound;
mod java261_clientbound;
mod java261_serverbound;
mod java262_clientbound;
mod java262_serverbound;
mod java263_clientbound;
mod java263_serverbound;
mod java264_clientbound;
mod java264_serverbound;
mod later;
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
    Java1213,
    Java1214,
    Java1215,
    #[default]
    Java1216,
    Java1218,
    Java1219,
    Java12111,
    Java261,
    Java262,
    Java263,
    Java264,
    Java2641,
}

macro_rules! ranges {
    ($table:ident, $registry:expr) => {
        match $registry {
            Registry::Block => $table::BLOCKS,
            Registry::BlockState => $table::BLOCK_STATES,
            Registry::Effect => $table::EFFECTS,
            Registry::Entity => $table::ENTITIES,
            Registry::Item => $table::ITEMS,
            Registry::Particle => $table::PARTICLES,
            Registry::Sound => $table::SOUNDS,
        }
    };
}

macro_rules! edge {
    ($name:ident, $minimum:ident, $clientbound:ident, $serverbound:ident) => {
        fn $name(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
            if self < Self::$minimum {
                return Some(id);
            }
            let table = match flow {
                Flow::Clientbound => ranges!($clientbound, registry),
                Flow::Serverbound => ranges!($serverbound, registry),
            };
            map(table, id)
        }
    };
}

impl Target {
    pub(super) fn clientbound_entity(self, legacy: usize) -> Option<usize> {
        if self <= Self::Java1215 {
            return self.registry_id(Registry::Entity, Flow::Clientbound, legacy);
        }
        // Boat models split into distinct entity types. Potion throws use the splash type.
        let base = match legacy {
            10 => 85,
            17 => 86,
            82 => 100,
            _ => return self.registry_id(Registry::Entity, Flow::Clientbound, legacy),
        };
        let id = self.java1219_id(Registry::Entity, Flow::Clientbound, base)?;
        let id = self.java12111_id(Registry::Entity, Flow::Clientbound, id)?;
        let id = self.java261_id(Registry::Entity, Flow::Clientbound, id)?;
        let id = self.java262_id(Registry::Entity, Flow::Clientbound, id)?;
        let id = self.java263_id(Registry::Entity, Flow::Clientbound, id)?;
        self.java264_id(Registry::Entity, Flow::Clientbound, id)
    }

    /// Composes the registry transitions in protocol order.
    pub fn registry_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self <= Self::Java1215 {
            let table = match (self, flow) {
                (Self::Java1213, Flow::Clientbound) => ranges!(java1213_clientbound, registry),
                (Self::Java1213, Flow::Serverbound) => ranges!(java1213_serverbound, registry),
                (Self::Java1214, Flow::Clientbound) => ranges!(java1214_clientbound, registry),
                (Self::Java1214, Flow::Serverbound) => ranges!(java1214_serverbound, registry),
                (_, Flow::Clientbound) => ranges!(java1215_clientbound, registry),
                (_, Flow::Serverbound) => ranges!(java1215_serverbound, registry),
            };
            return map(table, id);
        }
        match flow {
            Flow::Clientbound => {
                let modern = registry_id(registry, flow, id)?;
                let modern = self.java1218_id(registry, flow, modern)?;
                let modern = self.java1219_id(registry, flow, modern)?;
                let modern = self.java12111_id(registry, flow, modern)?;
                let modern = self.java261_id(registry, flow, modern)?;
                let modern = self.java262_id(registry, flow, modern)?;
                let modern = self.java263_id(registry, flow, modern)?;
                self.java264_id(registry, flow, modern)
            }
            Flow::Serverbound => {
                let modern = self.java264_id(registry, flow, id)?;
                let modern = self.java263_id(registry, flow, modern)?;
                let modern = self.java262_id(registry, flow, modern)?;
                let modern = self.java261_id(registry, flow, modern)?;
                let modern = self.java12111_id(registry, flow, modern)?;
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

    edge!(
        java1219_id,
        Java1219,
        java1219_clientbound,
        java1219_serverbound
    );
    edge!(
        java12111_id,
        Java12111,
        java12111_clientbound,
        java12111_serverbound
    );
    edge!(
        java261_id,
        Java261,
        java261_clientbound,
        java261_serverbound
    );
}

/// Maps a numeric ID by registry name, or by the block and its state properties.
pub fn registry_id(registry: Registry, flow: Flow, id: usize) -> Option<usize> {
    let ranges = match flow {
        Flow::Clientbound => ranges!(clientbound, registry),
        Flow::Serverbound => ranges!(serverbound, registry),
    };
    map(ranges, id)
}

fn map(ranges: &[Range], id: usize) -> Option<usize> {
    let index = ranges.partition_point(|&(first, _, _)| usize::from(first) <= id);
    let &(first, last, target) = ranges.get(index.checked_sub(1)?)?;
    (id <= usize::from(last)).then(|| usize::from(target) + id - usize::from(first))
}
