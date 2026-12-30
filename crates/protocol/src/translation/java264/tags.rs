mod vanilla;

use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};

type Defaults = &'static [(&'static str, &'static [usize])];

pub(in crate::translation) fn fill_missing(payload: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let registries = fields.int()?;
    let mut updated = Vec::with_capacity(payload.len());
    let mut absent = vanilla::GROUPS.to_vec();
    let mut changed = false;
    for _ in 0..registries {
        let registry = fields.string(32767)?;
        let count = fields.int()?;
        let entries = fields.rest();
        let mut missing = absent
            .iter()
            .position(|&(name, _)| name == registry)
            .map_or_else(Vec::new, |index| absent.remove(index).1.to_vec());
        for _ in 0..count {
            let key = fields.string(32767)?;
            missing.retain(|&(name, _)| name != key);
            let length = fields.int()?;
            ensure!(length <= fields.rest().len(), "Invalid tag entry count");
            for _ in 0..length {
                fields.int()?;
            }
        }
        changed |= !missing.is_empty();
        string(registry, &mut updated);
        varint(count + missing.len(), &mut updated);
        updated.extend_from_slice(&entries[..entries.len() - fields.rest().len()]);
        write_tags(missing, &mut updated);
    }
    fields.finish()?;
    if !changed && absent.is_empty() {
        return Ok(None);
    }
    let mut output = Vec::with_capacity(updated.len() + 2);
    varint(registries + absent.len(), &mut output);
    output.extend(updated);
    for (registry, tags) in absent {
        string(registry, &mut output);
        varint(tags.len(), &mut output);
        write_tags(tags.iter().copied(), &mut output);
    }
    Ok(Some(output))
}

fn write_tags<'a>(tags: impl IntoIterator<Item = (&'a str, &'a [usize])>, output: &mut Vec<u8>) {
    for (key, ids) in tags {
        string(key, output);
        varint(ids.len(), output);
        for &id in ids {
            varint(id, output);
        }
    }
}

#[test]
fn preserves_backend_tags_and_fills_absent_groups() -> Result<()> {
    let (entities, equipment) = vanilla::GROUPS[0];
    let custom = (equipment[0].0, &[13][..]);
    let mut existing = vec![1];
    string(entities, &mut existing);
    existing.push(1);
    write_tags([custom], &mut existing);

    let mut expected = Vec::new();
    varint(vanilla::GROUPS.len(), &mut expected);
    string(entities, &mut expected);
    varint(equipment.len(), &mut expected);
    write_tags(
        std::iter::once(custom).chain(equipment[1..].iter().copied()),
        &mut expected,
    );
    for &(key, tags) in &vanilla::GROUPS[1..] {
        string(key, &mut expected);
        varint(tags.len(), &mut expected);
        write_tags(tags.iter().copied(), &mut expected);
    }
    assert_eq!(fill_missing(&existing)?, Some(expected.clone()));
    assert_eq!(fill_missing(&expected)?, None);
    Ok(())
}
