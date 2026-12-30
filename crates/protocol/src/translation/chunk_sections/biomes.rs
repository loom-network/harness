use crate::packet::{Fields, MAX_PACKET, varint};
use anyhow::{Context, Result, ensure};

use super::{BIOMES_PER_SECTION, BLOCKS_PER_SECTION, MAX_SECTIONS};

pub(in crate::translation) fn packet(payload: &[u8]) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let count = fields.int()?;
    ensure!(
        count <= fields.rest().len() / 9,
        "Invalid biome column count"
    );
    let mut output = Vec::with_capacity(payload.len());
    varint(count, &mut output);
    let mut column = Vec::new();
    for _ in 0..count {
        output.extend_from_slice(fields.take(8)?);
        let mut section = Fields::new(fields.blob(MAX_PACKET)?);
        column.clear();
        let mut sections = 0;
        while !section.rest().is_empty() {
            sections += 1;
            ensure!(sections <= MAX_SECTIONS, "Too many biome sections");
            expand(&mut section, &mut column)?;
        }
        varint(column.len(), &mut output);
        output.extend_from_slice(&column);
    }
    fields.finish()?;
    Ok(output)
}

pub(super) fn expand(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let width = usize::from(fields.byte()?);
    ensure!(width <= 31, "Invalid biome palette width");
    if width == 0 {
        let biome = fields.int()?;
        ensure!(
            fields.int()? == 0,
            "Singleton biome palette has packed data"
        );
        output.push(0);
        varint(biome, output);
        return Ok(());
    }

    let mut source_palette = Vec::new();
    if width <= 3 {
        let length = fields.int()?;
        ensure!(
            (1..=1 << width).contains(&length),
            "Invalid biome palette length"
        );
        for _ in 0..length {
            source_palette.push(fields.int()?);
        }
    }
    let values_per_word = 64 / width;
    let words = BIOMES_PER_SECTION.div_ceil(values_per_word);
    ensure!(fields.int()? == words, "Invalid biome palette word count");
    let packed = fields.take(words * 8)?.as_chunks::<8>().0;
    let mut palette = Vec::new();
    let mut indices = [0; BIOMES_PER_SECTION];
    for (quart, index) in indices.iter_mut().enumerate() {
        let word = u64::from_be_bytes(packed[quart / values_per_word]);
        let raw = ((word >> (quart % values_per_word * width)) & ((1 << width) - 1)) as usize;
        let biome = if source_palette.is_empty() {
            raw
        } else {
            *source_palette
                .get(raw)
                .context("Invalid biome palette index")?
        };
        *index = palette
            .iter()
            .position(|&existing| existing == biome)
            .unwrap_or_else(|| {
                palette.push(biome);
                palette.len() - 1
            });
    }
    write_blocks(&palette, &indices, output);
    Ok(())
}

fn write_blocks(palette: &[usize], indices: &[usize; BIOMES_PER_SECTION], output: &mut Vec<u8>) {
    if palette.len() == 1 {
        output.push(0);
        varint(palette[0], output);
        return;
    }
    // A legacy section has at most 64 biomes, so the destination can use a local palette.
    let width = (palette.len() - 1).ilog2() as usize + 1;
    let values_per_word = 64 / width;
    output.push(width as u8);
    varint(palette.len(), output);
    for &biome in palette {
        varint(biome, output);
    }
    for first in (0..BLOCKS_PER_SECTION).step_by(values_per_word) {
        let mut word = 0u64;
        for (offset, block) in
            (first..(first + values_per_word).min(BLOCKS_PER_SECTION)).enumerate()
        {
            let quart_x = (block & 15) >> 2;
            let quart_z = ((block >> 4) & 15) >> 2;
            let quart_y = block >> 10;
            let quart = (quart_y << 4) | (quart_z << 2) | quart_x;
            word |= (indices[quart] as u64) << (offset * width);
        }
        output.extend_from_slice(&word.to_be_bytes());
    }
}

#[test]
fn expands_each_quart_to_its_four_by_four_by_four_block_cube() -> Result<()> {
    let mut legacy = vec![1, 2, 5, 9, 1];
    legacy.extend((1u64 << 21).to_be_bytes());
    let mut translated = Vec::new();
    expand(&mut Fields::new(&legacy), &mut translated)?;
    assert_eq!(&translated[..4], &[1, 2, 5, 9]);
    let words = translated[4..].as_chunks::<8>().0;
    assert_eq!(words.len(), 64);
    let expected = 0x00f0_00f0_00f0_00f0u64.to_be_bytes();
    for (index, word) in words.iter().enumerate() {
        assert_eq!(
            *word,
            if (17..=29).contains(&index) && index % 4 == 1 {
                expected
            } else {
                [0; 8]
            }
        );
    }
    Ok(())
}
