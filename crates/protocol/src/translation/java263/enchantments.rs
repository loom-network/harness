mod predicates;
mod providers;

use crate::packet::Fields;
use anyhow::Result;

use super::super::nbt::tree::{Compound, Tag};

pub(super) fn rewrite(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    let mut value = Tag::read(fields)?;
    visit(&mut value)?;
    value.write(output)
}

fn visit(value: &mut Tag<'_>) -> Result<()> {
    match value {
        Tag::Compound(compound) => {
            condition(compound)?;
            providers::block_state_schema(compound)?;
            for child in compound.values_mut() {
                visit(child)?;
            }
        }
        Tag::List(_, entries) => {
            for entry in entries {
                visit(entry)?;
            }
        }
        Tag::Scalar(_, _) => {}
    }
    Ok(())
}

#[test]
fn keeps_enchantment_block_effects_with_the_new_state_schema() -> Result<()> {
    let mut state = Compound::default();
    state.set(b"Name".as_slice(), Tag::string(b"minecraft:frosted_ice")?);
    let mut provider = Compound::default();
    provider.set(
        b"type".as_slice(),
        Tag::string(b"minecraft:simple_state_provider")?,
    );
    provider.set(b"state".as_slice(), Tag::Compound(state));
    let mut value = Tag::Compound(provider);
    visit(&mut value)?;
    let Tag::Compound(value) = value else {
        unreachable!()
    };
    assert_eq!(
        value.get(b"type").and_then(Tag::text),
        Some(b"minecraft:simple".as_slice())
    );
    let Some(Tag::Compound(state)) = value.get(b"state") else {
        anyhow::bail!("Missing state")
    };
    assert_eq!(
        state.get(b"id").and_then(Tag::text),
        Some(b"minecraft:frosted_ice".as_slice())
    );
    Ok(())
}

fn condition(compound: &mut Compound<'_>) -> Result<()> {
    let Some(kind) = compound.take(b"condition") else {
        return Ok(());
    };
    let name = kind.text().unwrap_or_default();
    let name = name.strip_prefix(b"minecraft:").unwrap_or(name);
    let selected = match name {
        b"block_state_property" => {
            compound.rename(b"block", b"blocks");
            compound.rename(b"properties", b"state");
            Tag::string(b"minecraft:match_block")?
        }
        b"value_check" => {
            providers::rewrite_integer(compound, b"value")?;
            compound.rename(b"range", b"test");
            providers::rewrite_range(compound, b"test")?;
            Tag::string(b"minecraft:int_value_check")?
        }
        b"time_check" => {
            providers::rewrite_range(compound, b"value")?;
            kind
        }
        b"random_chance" => {
            providers::rewrite_float(compound, b"chance")?;
            kind
        }
        b"entity_properties" => {
            if let Some(Tag::Compound(predicate)) = compound.get_mut(b"predicate") {
                predicates::entity(predicate);
            }
            kind
        }
        b"damage_source_properties" => {
            if let Some(Tag::Compound(predicate)) = compound.get_mut(b"predicate") {
                predicates::damage(predicate)?;
            }
            kind
        }
        _ => kind,
    };
    compound.set(b"type".as_slice(), selected);
    Ok(())
}
