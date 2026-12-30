use super::{Book, Entry, Input, RecipeKind, item_display, item_set, published_item};
use crate::packet::{Fields, string, varint};
use crate::translation::inventory;
use anyhow::{Result, bail, ensure};
use std::collections::{BTreeMap, BTreeSet};

const INPUT_KEYS: [&str; 7] = [
    "furnace_input",
    "blast_furnace_input",
    "smoker_input",
    "campfire_input",
    "smithing_template",
    "smithing_base",
    "smithing_addition",
];

pub(super) fn decode(data: &[u8]) -> Result<(Book, Vec<u8>)> {
    let mut fields = Fields::new(data);
    let count = super::count(&mut fields, 16384)?;
    let mut book = Book::default();
    let mut groups = BTreeMap::new();
    let mut inputs = BTreeMap::<&str, BTreeSet<usize>>::new();
    let mut stones = Vec::new();
    for _ in 0..count {
        let name = fields.string(32767)?.to_owned();
        let kind = fields.int()?;
        match kind {
            0 | 1 | 15..=18 => {
                let group = fields.string(32767)?;
                let group_id = if group.is_empty() {
                    0
                } else {
                    let id = groups.len() + 1;
                    *groups.entry(group.to_owned()).or_insert(id)
                };
                let category = fields.int()?;
                let (recipe, notify) = if kind <= 1 {
                    craft(&mut fields, kind)?
                } else {
                    let ingredient = read_input(&mut fields)?;
                    inputs
                        .entry(INPUT_KEYS[kind - 15])
                        .or_default()
                        .extend(ingredient.iter().copied());
                    let output = item(&mut fields)?;
                    let experience = fields.take(4)?.try_into()?;
                    let ticks = fields.int()?;
                    (
                        RecipeKind::Furnace {
                            ingredient,
                            output,
                            experience,
                            ticks,
                            kind: kind - 15,
                        },
                        true,
                    )
                };
                let entry = Entry::new(name, group_id, category, recipe, notify)?;
                book.insert(entry)?;
            }
            2..=14 | 22 => {
                // Recipes with a computed output have no fixed recipe book display.
                fields.int()?;
            }
            19 => {
                fields.string(32767)?;
                let ingredient = read_input(&mut fields)?;
                let output = item(&mut fields)?;
                stones.push((name, ingredient, output));
            }
            20 | 21 => {
                for key in &INPUT_KEYS[4..] {
                    inputs
                        .entry(key)
                        .or_default()
                        .extend(read_input(&mut fields)?);
                }
                if kind == 20 {
                    item(&mut fields)?;
                }
            }
            _ => bail!("Unsupported 1.21.1 recipe serializer {kind}"),
        }
    }
    fields.finish()?;
    let mut update = vec![0x7e];
    varint(inputs.len(), &mut update);
    for (key, ids) in inputs {
        string(&format!("minecraft:{key}"), &mut update);
        varint(ids.len(), &mut update);
        for id in ids {
            varint(id, &mut update);
        }
    }
    stones.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    varint(stones.len(), &mut update);
    for (_, input, result) in stones {
        item_set(&input, &mut update);
        item_display(&result, &mut update);
    }
    Ok((book, update))
}

fn craft(fields: &mut Fields<'_>, kind: usize) -> Result<(RecipeKind, bool)> {
    let (width, height, count) = if kind == 0 {
        let width = fields.int()?;
        let height = fields.int()?;
        ensure!(
            (1..=3).contains(&width) && (1..=3).contains(&height),
            "Invalid crafting grid"
        );
        (width, height, width * height)
    } else {
        (0, 0, super::count(fields, 9)?)
    };
    let ingredients = (0..count)
        .map(|_| read_input(fields))
        .collect::<Result<Vec<_>>>()?;
    let output = item(fields)?;
    let notify = kind != 0 || super::boolean(fields)?;
    Ok((
        RecipeKind::Craft {
            width,
            height,
            ingredients,
            output,
        },
        notify,
    ))
}

fn item(fields: &mut Fields<'_>) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    inventory::slot(fields, &mut output, 0)?;
    Ok(output)
}

fn read_input(fields: &mut Fields<'_>) -> Result<Input> {
    let count = super::count(fields, 4096)?;
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        if let Some(id) = published_item(&item(fields)?)? {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}
