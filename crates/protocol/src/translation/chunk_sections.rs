pub(super) mod biomes;
mod fluids;

use super::{Flow, Registry, Target};
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, ensure};

const BLOCKS_PER_SECTION: usize = 4096;
const BIOMES_PER_SECTION: usize = 64;
const MAX_SECTIONS: usize = 256;

/// Converts a column's section payload from the 1.21.1 layout to 1.21.6.
/// The biome registry order is preserved from backend configuration.
pub fn translate_chunk_sections(sections: &[u8]) -> Result<Vec<u8>> {
    Target::Java1216.chunk_sections(sections)
}

impl Target {
    pub(super) fn chunk_sections(self, sections: &[u8]) -> Result<Vec<u8>> {
        let mut input = Fields::new(sections);
        let mut output = Vec::with_capacity(sections.len());
        let mut count = 0;
        while !input.rest().is_empty() {
            count += 1;
            ensure!(count <= MAX_SECTIONS, "Too many chunk sections");
            let non_air = input.take(2)?;
            ensure!(
                usize::from(u16::from_be_bytes(non_air.try_into()?)) <= BLOCKS_PER_SECTION,
                "Invalid block count"
            );
            output.extend_from_slice(non_air);
            let fluid_offset = output.len();
            let sent_fluid_count = self >= Self::Java261;
            if sent_fluid_count {
                output.extend([0; 2]);
            }
            let fluid_count = palette(&mut input, Palette::Blocks, &mut output, self)?;
            if sent_fluid_count {
                output[fluid_offset..fluid_offset + 2]
                    .copy_from_slice(&(fluid_count as u16).to_be_bytes());
            }
            if self >= Self::Java264 {
                biomes::expand(&mut input, &mut output)?;
            } else {
                palette(&mut input, Palette::Biomes, &mut output, self)?;
            }
        }
        Ok(output)
    }
}

#[derive(Clone, Copy)]
enum Palette {
    Blocks,
    Biomes,
}

impl Palette {
    fn count(self) -> usize {
        match self {
            Self::Blocks => BLOCKS_PER_SECTION,
            Self::Biomes => BIOMES_PER_SECTION,
        }
    }

    fn indirect_limit(self) -> usize {
        match self {
            Self::Blocks => 8,
            Self::Biomes => 3,
        }
    }

    fn valid_width(self, width: usize) -> bool {
        match self {
            Self::Blocks => matches!(width, 0 | 4..=8 | 15),
            Self::Biomes => width <= 31,
        }
    }

    fn map_id(self, id: usize, target: Target) -> Result<usize> {
        match self {
            Self::Blocks => target
                .registry_id(Registry::BlockState, Flow::Clientbound, id)
                .context("Unknown chunk block state"),
            Self::Biomes => Ok(id),
        }
    }
}

fn palette(
    input: &mut Fields<'_>,
    kind: Palette,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<usize> {
    let width = usize::from(input.byte()?);
    ensure!(kind.valid_width(width), "Invalid chunk palette width");
    let count_fluids = matches!(kind, Palette::Blocks) && target >= Target::Java261;
    let expanded_width =
        if matches!(kind, Palette::Blocks) && width == 15 && target >= Target::Java263 {
            16
        } else {
            width
        };
    output.push(expanded_width as u8);
    if width == 0 {
        let id = input.int()?;
        varint(kind.map_id(id, target)?, output);
        ensure!(input.int()? == 0, "Singleton palette has packed data");
        if target < Target::Java1215 {
            varint(0, output);
        }
        return Ok(if count_fluids && fluids::contains(id) {
            BLOCKS_PER_SECTION
        } else {
            0
        });
    }
    let local = width <= kind.indirect_limit();
    let mut local_fluids = Vec::new();
    if local {
        let length = input.int()?;
        ensure!(
            (1..=1 << width).contains(&length),
            "Invalid local palette size"
        );
        varint(length, output);
        for _ in 0..length {
            let id = input.int()?;
            varint(kind.map_id(id, target)?, output);
            if count_fluids {
                local_fluids.push(fluids::contains(id));
            }
        }
    }
    let per_word = 64 / width;
    let words = kind.count().div_ceil(per_word);
    ensure!(input.int()? == words, "Invalid chunk palette word count");
    if target < Target::Java1215 {
        varint(words, output);
    }
    let packed = input.take(words * 8)?;
    if !local && matches!(kind, Palette::Blocks) {
        return translate_direct_blocks(packed, width, expanded_width, output, target);
    }
    output.extend_from_slice(packed);
    if count_fluids && local_fluids.contains(&true) {
        return fluids::indirect(packed, width, &local_fluids);
    }
    Ok(0)
}

fn translate_direct_blocks(
    packed: &[u8],
    width: usize,
    expanded_width: usize,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<usize> {
    let per_word = 64 / width;
    ensure!(
        per_word == 64 / expanded_width,
        "Direct palette packing changed"
    );
    let mask = (1u64 << width) - 1;
    let output_mask = (1u64 << expanded_width) - 1;
    let mut blocks_left = BLOCKS_PER_SECTION;
    let mut fluid_count = 0;
    for bytes in packed.as_chunks::<8>().0 {
        let word = u64::from_be_bytes(*bytes);
        let count = per_word.min(blocks_left);
        let mut translated = 0u64;
        for offset in 0..count {
            let shift = offset * width;
            let state = ((word >> shift) & mask) as usize;
            if target >= Target::Java261 && fluids::contains(state) {
                fluid_count += 1;
            }
            let mapped = Palette::Blocks.map_id(state, target)? as u64;
            ensure!(
                mapped <= output_mask,
                "Block state exceeds direct palette width"
            );
            translated |= mapped << (offset * expanded_width);
        }
        output.extend_from_slice(&translated.to_be_bytes());
        blocks_left -= count;
    }
    Ok(fluid_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_singleton_sections() -> Result<()> {
        let legacy = [0x10, 0, 0, 84, 0, 0, 7, 0];
        let target = [0x10, 0, 0, 90, 0, 7];
        assert_eq!(translate_chunk_sections(&legacy)?, target);
        assert!(translate_chunk_sections(&legacy[..7]).is_err());
        Ok(())
    }

    #[test]
    fn retains_the_word_counts_for_1_21_4() -> Result<()> {
        let empty = [0, 0, 0, 0, 0, 0, 7, 0];
        assert_eq!(Target::Java1214.chunk_sections(&empty)?, empty);
        Ok(())
    }

    #[test]
    fn rewrites_indirect_palette_without_repacking_indices() -> Result<()> {
        let packed = [0x10; 256 * 8];
        let mut legacy = vec![8, 0, 4, 2, 0, 84];
        varint(256, &mut legacy);
        legacy.extend_from_slice(&packed);
        legacy.extend([0, 0, 0]);

        let mut modern = vec![8, 0, 4, 2, 0, 90];
        modern.extend_from_slice(&packed);
        modern.extend([0, 0]);
        assert_eq!(translate_chunk_sections(&legacy)?, modern);
        Ok(())
    }

    #[test]
    fn counts_fluid_blocks_and_waterlogged_states_for_26_1() -> Result<()> {
        let mut legacy = vec![8, 0, 4, 3, 0, 80];
        varint(2874, &mut legacy); // Waterlogged oak stairs.
        varint(256, &mut legacy);
        legacy.extend([0x21; 256 * 8]);
        legacy.extend([0, 0, 0]);
        let output = Target::Java261.chunk_sections(&legacy)?;
        assert_eq!(&output[..4], &[8, 0, 16, 0]);
        assert_eq!(&output[output.len() - 2..], &[0, 0]);

        let singleton = [16, 0, 0, 80, 0, 0, 7, 0];
        let output = Target::Java261.chunk_sections(&singleton)?;
        assert_eq!(&output[..4], &[16, 0, 16, 0]);
        Ok(())
    }

    #[test]
    fn translates_direct_palette_state_ids() -> Result<()> {
        let mut legacy = vec![0x10, 0, 15];
        let num_words = BLOCKS_PER_SECTION / 4;
        varint(num_words, &mut legacy);
        let legacy_word = 84u64 * (1 + (1 << 15) + (1 << 30) + (1 << 45));
        for _ in 0..num_words {
            legacy.extend_from_slice(&legacy_word.to_be_bytes());
        }
        legacy.extend([0, 7, 0]);
        let output = translate_chunk_sections(&legacy)?;
        let target_word = 90u64 * (1 + (1 << 15) + (1 << 30) + (1 << 45));
        assert_eq!(&output[..3], &[0x10, 0, 15]);
        assert!(
            output[3..output.len() - 2]
                .as_chunks::<8>()
                .0
                .iter()
                .all(|word| *word == target_word.to_be_bytes())
        );
        assert_eq!(&output[output.len() - 2..], &[0, 7]);

        let output = Target::Java263.chunk_sections(&legacy)?;
        assert_eq!(&output[..5], &[0x10, 0, 0x10, 0, 16]);
        let state = Target::Java263
            .registry_id(Registry::BlockState, Flow::Clientbound, 84)
            .unwrap();
        let first_word = u64::from_be_bytes(output[5..13].try_into()?);
        assert_eq!(
            first_word,
            (state as u64) * (1 + (1 << 16) + (1 << 32) + (1 << 48))
        );
        Ok(())
    }
}
