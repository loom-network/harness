use super::{Entry, RecipeKind, item_display, item_set};
use crate::packet::varint;
use crate::translation::{Flow, Registry, Target};
use anyhow::{Context, Result};

impl Entry {
    pub(super) fn new(
        name: String,
        group: usize,
        category: usize,
        recipe: RecipeKind,
        notify: bool,
        target: Target,
    ) -> Result<Self> {
        let mut display = Vec::new();
        let (category, requirements) = match recipe {
            RecipeKind::Craft {
                width,
                height,
                ingredients,
                output,
            } => {
                if width == 0 {
                    display.push(0);
                } else {
                    display.push(1);
                    varint(width, &mut display);
                    varint(height, &mut display);
                }
                varint(ingredients.len(), &mut display);
                for input in &ingredients {
                    input_display(input, &mut display, target);
                }
                item_display(&output, &mut display, target)?;
                station("crafting_table", &mut display, target)?;
                (category.min(3), ingredients)
            }
            RecipeKind::Furnace {
                ingredient,
                output,
                experience,
                ticks,
                kind,
            } => {
                display.push(2);
                input_display(&ingredient, &mut display, target);
                display.push(1); // Any fuel.
                item_display(&output, &mut display, target)?;
                let (station_name, category) = match kind {
                    0 => ("furnace", 4 + category.min(2)),
                    1 => ("blast_furnace", if category == 1 { 7 } else { 8 }),
                    2 => ("smoker", 9),
                    _ => ("campfire", 12),
                };
                station(station_name, &mut display, target)?;
                varint(ticks, &mut display);
                display.extend(experience);
                (category, vec![ingredient])
            }
        };
        let mut book_data = display.clone();
        varint(group, &mut book_data);
        varint(category, &mut book_data);
        book_data.push(1);
        varint(
            requirements
                .iter()
                .filter(|input| !input.is_empty())
                .count(),
            &mut book_data,
        );
        for input in requirements.iter().filter(|input| !input.is_empty()) {
            item_set(input, &mut book_data);
        }
        Ok(Self {
            name,
            display,
            book_data,
            notify,
        })
    }
}

fn station(name: &str, output: &mut Vec<u8>, target: Target) -> Result<()> {
    let id = crate::registry::item(name)?;
    let item = target
        .registry_id(Registry::Item, Flow::Clientbound, id)
        .context("Missing crafting station")?;
    output.push(if target >= Target::Java261 { 4 } else { 2 });
    varint(item, output);
    Ok(())
}

fn input_display(ids: &[usize], output: &mut Vec<u8>, target: Target) {
    let item = if target >= Target::Java261 { 4 } else { 2 };
    match ids {
        [] => output.push(0),
        [id] => {
            output.push(item);
            varint(*id, output);
        }
        _ => {
            output.push(if target >= Target::Java261 { 10 } else { 7 });
            varint(ids.len(), output);
            for id in ids {
                output.push(item);
                varint(*id, output);
            }
        }
    }
}
