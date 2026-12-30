// Generated from ViaVersion 5.13.2 mappings 26.3 to 26.4.
// Regenerate with node tools/protocol/generate-via-registry-tables.cjs.

use super::Range;

mod block_states_0;
mod blocks_0;
mod command_arguments_0;
mod effects_0;
mod entities_0;
mod item_components_0;
mod items_0;
mod particles_0;
mod sounds_0;
mod sounds_1;
mod sounds_2;

pub(super) const BLOCKS: &[Range] = blocks_0::RANGES;
pub(super) const BLOCK_STATES: &[Range] = block_states_0::RANGES;
pub(super) const ENTITIES: &[Range] = entities_0::RANGES;
pub(super) const EFFECTS: &[Range] = effects_0::RANGES;
pub(super) const ITEMS: &[Range] = items_0::RANGES;
pub(super) const PARTICLES: &[Range] = particles_0::RANGES;
pub(super) const SOUNDS: &[Range] =
    &join::<565>(&[sounds_0::RANGES, sounds_1::RANGES, sounds_2::RANGES]);
pub(super) const ITEM_COMPONENTS: &[Range] = item_components_0::RANGES;
pub(super) const COMMAND_ARGUMENTS: &[Range] = command_arguments_0::RANGES;

const fn join<const LENGTH: usize>(parts: &[&[Range]]) -> [Range; LENGTH] {
    let mut output = [(0, 0, 0); LENGTH];
    let mut offset = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut index = 0;
        while index < parts[part].len() {
            output[offset] = parts[part][index];
            offset += 1;
            index += 1;
        }
        part += 1;
    }
    assert!(offset == LENGTH);
    output
}
