use super::{Flow, Registry, Target, java262_clientbound as to, java262_serverbound as from, map};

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

    pub(in crate::translation) fn modern_attribute(self, id: usize) -> Option<usize> {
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
        if self >= Self::Java262 {
            map(to::ITEM_COMPONENTS, id)
        } else {
            Some(id)
        }
    }
}
