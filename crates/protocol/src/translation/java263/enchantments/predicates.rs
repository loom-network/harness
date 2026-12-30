use anyhow::Result;

use super::{Compound, Tag};

pub(super) fn entity(predicate: &mut Compound<'_>) {
    predicate.rename(b"type", b"minecraft:entity_type");
    if let Some(Tag::Compound(mut specific)) = predicate.take(b"type_specific")
        && let Some(kind) = specific.take(b"type")
    {
        let value = kind.text().unwrap_or_default();
        let value = value.strip_prefix(b"minecraft:").unwrap_or(value);
        let key = match value {
            b"slime" => b"cube_mob".as_slice(),
            value => value,
        };
        let mut field = b"minecraft:type_specific/".to_vec();
        field.extend_from_slice(key);
        predicate.set(field, Tag::Compound(specific));
    }
    for key in [b"vehicle".as_slice(), b"passenger", b"targeted_entity"] {
        if let Some(Tag::Compound(nested)) = predicate.get_mut(key) {
            entity(nested);
        }
    }
}

pub(super) fn damage(predicate: &mut Compound<'_>) -> Result<()> {
    if let Some(Tag::List(10, tags)) = predicate.get_mut(b"tags") {
        for tag in tags {
            if let Tag::Compound(entry) = tag
                && let Some(id) = entry.get(b"id").and_then(Tag::text)
                && !id.starts_with(b"#")
            {
                let mut tagged = vec![b'#'];
                tagged.extend_from_slice(id);
                entry.set(b"id".as_slice(), Tag::string(&tagged)?);
            }
        }
    }
    for key in [b"source_entity".as_slice(), b"direct_entity"] {
        if let Some(Tag::Compound(nested)) = predicate.get_mut(key) {
            entity(nested);
        }
    }
    Ok(())
}
