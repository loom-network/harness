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
            palette(&mut input, Palette::Blocks, &mut output, self)?;
            palette(&mut input, Palette::Biomes, &mut output, self)?;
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
) -> Result<()> {
    let width = usize::from(input.byte()?);
    ensure!(kind.valid_width(width), "Invalid chunk palette width");
    output.push(width as u8);
    if width == 0 {
        varint(kind.map_id(input.int()?, target)?, output);
        ensure!(input.int()? == 0, "Singleton palette has packed data");
        return Ok(());
    }
    let local = width <= kind.indirect_limit();
    if local {
        let length = input.int()?;
        ensure!(
            (1..=1 << width).contains(&length),
            "Invalid local palette size"
        );
        varint(length, output);
        for _ in 0..length {
            varint(kind.map_id(input.int()?, target)?, output);
        }
    }
    let per_word = 64 / width;
    let words = kind.count().div_ceil(per_word);
    ensure!(input.int()? == words, "Invalid chunk palette word count");
    let packed = input.take(words * 8)?;
    if !local && matches!(kind, Palette::Blocks) {
        translate_direct_blocks(packed, width, output, target)?;
    } else {
        output.extend_from_slice(packed);
    }
    Ok(())
}

fn translate_direct_blocks(
    packed: &[u8],
    width: usize,
    output: &mut Vec<u8>,
    target: Target,
) -> Result<()> {
    let per_word = 64 / width;
    let mask = (1u64 << width) - 1;
    let mut blocks_left = BLOCKS_PER_SECTION;
    for bytes in packed.as_chunks::<8>().0 {
        let word = u64::from_be_bytes(*bytes);
        let count = per_word.min(blocks_left);
        let mut translated = 0u64;
        for offset in 0..count {
            let shift = offset * width;
            let state = ((word >> shift) & mask) as usize;
            let mapped = Palette::Blocks.map_id(state, target)? as u64;
            ensure!(mapped <= mask, "Block state exceeds direct palette width");
            translated |= mapped << shift;
        }
        output.extend_from_slice(&translated.to_be_bytes());
        blocks_left -= count;
    }
    Ok(())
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
        Ok(())
    }
}
