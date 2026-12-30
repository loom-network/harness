use super::{
    Flow, Registry, Target, java262_clientbound as to, java262_serverbound as from,
    java1213_clientbound, java1214_clientbound, map,
};
use super::{java263_clientbound as to263, java263_serverbound as from263};
use super::{java264_clientbound as to264, java264_serverbound as from264};

impl Target {
    pub(super) fn java262_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self < Self::Java262 {
            return Some(id);
        }
        let ranges = match registry {
            Registry::Block => [to::BLOCKS, from::BLOCKS],
            Registry::BlockState => [to::BLOCK_STATES, from::BLOCK_STATES],
            Registry::Entity => [to::ENTITIES, from::ENTITIES],
            Registry::Item => [to::ITEMS, from::ITEMS],
            Registry::Particle => [to::PARTICLES, from::PARTICLES],
            Registry::Sound => [to::SOUNDS, from::SOUNDS],
            Registry::Effect => return Some(id),
        };
        map(ranges[usize::from(matches!(flow, Flow::Serverbound))], id)
    }

    pub(super) fn java263_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self < Self::Java263 {
            return Some(id);
        }
        let ranges = match registry {
            Registry::Block => [to263::BLOCKS, from263::BLOCKS],
            Registry::BlockState => [to263::BLOCK_STATES, from263::BLOCK_STATES],
            Registry::Entity => [to263::ENTITIES, from263::ENTITIES],
            Registry::Item => [to263::ITEMS, from263::ITEMS],
            Registry::Particle => [to263::PARTICLES, from263::PARTICLES],
            Registry::Sound => [to263::SOUNDS, from263::SOUNDS],
            Registry::Effect => return Some(id),
        };
        map(ranges[usize::from(matches!(flow, Flow::Serverbound))], id)
    }

    pub(super) fn java264_id(self, registry: Registry, flow: Flow, id: usize) -> Option<usize> {
        if self < Self::Java264 {
            return Some(id);
        }
        let ranges = match registry {
            Registry::Block => [to264::BLOCKS, from264::BLOCKS],
            Registry::BlockState => [to264::BLOCK_STATES, from264::BLOCK_STATES],
            Registry::Entity => [to264::ENTITIES, from264::ENTITIES],
            Registry::Item => [to264::ITEMS, from264::ITEMS],
            Registry::Particle => [to264::PARTICLES, from264::PARTICLES],
            Registry::Sound => [to264::SOUNDS, from264::SOUNDS],
            Registry::Effect => [to264::EFFECTS, from264::EFFECTS],
        };
        map(ranges[usize::from(matches!(flow, Flow::Serverbound))], id)
    }

    pub(in crate::translation) fn modern_attribute(self, id: usize) -> Option<usize> {
        if self <= Self::Java1215 {
            return match id {
                0..=7 => Some(id),
                9..=32 => Some(id - 1),
                _ => None,
            };
        }
        if self >= Self::Java262 {
            map(to::ATTRIBUTES, id)
        } else {
            Some(id)
        }
    }

    pub(in crate::translation) fn modern_block_entity(self, id: usize) -> Option<usize> {
        if self >= Self::Java262 {
            map(to::BLOCK_ENTITIES, id)
        } else {
            Some(id)
        }
    }

    pub(in crate::translation) fn modern_component(self, id: usize) -> Option<usize> {
        let id = if self >= Self::Java262 {
            map(to::ITEM_COMPONENTS, id)?
        } else {
            id
        };
        let id = if self >= Self::Java263 {
            map(to263::ITEM_COMPONENTS, id)?
        } else {
            id
        };
        if self >= Self::Java264 {
            map(to264::ITEM_COMPONENTS, id)
        } else {
            Some(id)
        }
    }

    pub(in crate::translation) fn modern_argument(self, id: usize) -> Option<usize> {
        if self <= Self::Java1214 {
            return match id {
                0..=16 => Some(id),
                18..=47 => Some(id - 1),
                49..=54 => Some(id - 2),
                56 => Some(53),
                _ => None,
            };
        }
        if self == Self::Java1215 {
            return match id {
                0..=16 => Some(id),
                18..=54 => Some(id - 1),
                56 => Some(54),
                _ => None,
            };
        }
        let id = if self >= Self::Java263 {
            map(to263::COMMAND_ARGUMENTS, id)?
        } else {
            id
        };
        if self >= Self::Java264 {
            map(to264::COMMAND_ARGUMENTS, id)
        } else {
            Some(id)
        }
    }

    pub(in crate::translation) fn legacy_component(self, id: usize) -> Option<usize> {
        let table = match self {
            Self::Java1213 => java1213_clientbound::LEGACY_COMPONENTS,
            Self::Java1214 => java1214_clientbound::LEGACY_COMPONENTS,
            _ => return None,
        };
        map(table, id)
    }
}
