use crate::packet::{Fields, varint};
use anyhow::{Result, ensure};

pub(super) fn write(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let mut mask = Vec::new();
    for _ in 0..4 {
        let words = fields.int()?;
        ensure!(
            words <= fields.rest().len() / 8,
            "Invalid light mask length"
        );
        let data = fields.take(words * 8)?;
        mask.clear();
        // Legacy masks store big-endian longs. 26.3 sends little-endian bytes.
        for word in data.as_chunks::<8>().0 {
            mask.extend(word.iter().rev());
        }
        while mask.last() == Some(&0) {
            mask.pop();
        }
        varint(mask.len(), output);
        output.extend_from_slice(&mask);
    }
    output.extend_from_slice(fields.rest());
    Ok(())
}

#[test]
fn preserves_mask_bits_and_light_arrays() -> Result<()> {
    let mut input = vec![2];
    input.extend(0x0100u64.to_be_bytes());
    input.extend(0x04u64.to_be_bytes());
    input.extend([0, 1]);
    input.extend(0x02u64.to_be_bytes());
    input.push(0);
    let layers = [1, 3, 0xff, 0x11, 0x80, 0];
    input.extend(layers);

    let mut output = Vec::new();
    write(&mut Fields::new(&input), &mut output)?;
    assert_eq!(&output[..14], &[9, 0, 1, 0, 0, 0, 0, 0, 0, 4, 0, 1, 2, 0]);
    assert_eq!(&output[14..], &layers);
    assert!(write(&mut Fields::new(&input[..4]), &mut Vec::new()).is_err());
    Ok(())
}
