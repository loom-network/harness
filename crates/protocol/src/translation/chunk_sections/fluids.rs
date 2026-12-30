use anyhow::{Context, Result};

use super::BLOCKS_PER_SECTION;

const LEGACY_FLUIDS: &[u8] = include_bytes!("../../../registries/767/fluid-states.bin");

pub(super) fn contains(state: usize) -> bool {
    LEGACY_FLUIDS
        .get(state / 8)
        .is_some_and(|byte| byte & (1 << (state % 8)) != 0)
}

pub(super) fn indirect(packed: &[u8], width: usize, palette: &[bool]) -> Result<usize> {
    let per_word = 64 / width;
    let mask = (1u64 << width) - 1;
    let mut remaining = BLOCKS_PER_SECTION;
    let mut filled = 0;
    for bytes in packed.as_chunks::<8>().0 {
        let word = u64::from_be_bytes(*bytes);
        let count = remaining.min(per_word);
        for index in 0..count {
            let id = ((word >> (index * width)) & mask) as usize;
            filled += usize::from(
                *palette
                    .get(id)
                    .context("Chunk palette index out of range")?,
            );
        }
        remaining -= count;
    }
    Ok(filled)
}
