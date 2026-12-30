mod decode;
mod display;

use crate::packet::{Fields, string, varint};
use crate::translation::Target;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

type Input = Vec<usize>;

enum RecipeKind {
    Craft {
        width: usize,
        height: usize,
        ingredients: Vec<Input>,
        output: Vec<u8>,
    },
    Furnace {
        ingredient: Input,
        output: Vec<u8>,
        experience: [u8; 4],
        ticks: usize,
        kind: usize,
    },
}

struct Entry {
    name: String,
    display: Vec<u8>,
    book_data: Vec<u8>,
    notify: bool,
}

/// Per-backend recipe identities for revisions that allocate numeric display IDs.
#[derive(Default)]
pub struct Book {
    names: BTreeMap<String, usize>,
    entries: Vec<Entry>,
}

impl Book {
    pub fn configure(&mut self, payload: &[u8], target: Target) -> Result<Vec<u8>> {
        let (book, update) = decode::decode(payload, target)?;
        *self = book;
        Ok(update)
    }

    pub fn update(&self, payload: &[u8]) -> Result<Vec<Vec<u8>>> {
        let mut fields = Fields::new(payload);
        let action = fields.int()?;
        ensure!(action <= 2, "Invalid recipe unlock action");
        let mut settings = vec![0x45];
        settings.extend_from_slice(fields.take(8)?);
        let ids = self.ids(&mut fields)?;
        let highlighted = if action == 0 {
            self.ids(&mut fields)?
        } else {
            BTreeSet::new()
        };
        fields.finish()?;
        let mut book = vec![if action == 2 { 0x44 } else { 0x43 }];
        varint(ids.len(), &mut book);
        for id in ids {
            varint(id, &mut book);
            if action != 2 {
                let entry = &self.entries[id];
                book.extend_from_slice(&entry.book_data);
                book.push(
                    (u8::from(action == 1 && entry.notify))
                        | (u8::from(action == 1 || highlighted.contains(&id)) << 1),
                );
            }
        }
        if action != 2 {
            book.push(u8::from(action == 0));
        }
        Ok(vec![settings, book])
    }

    pub fn response(&self, payload: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut fields = Fields::new(payload);
        let window = fields.byte()?;
        let name = fields.string(32767)?;
        fields.finish()?;
        let Some(&id) = self.names.get(name) else {
            return Ok(None);
        };
        let mut response = vec![0x38];
        varint(window.into(), &mut response);
        response.extend_from_slice(&self.entries[id].display);
        Ok(Some(response))
    }

    pub fn request(&self, payload: &[u8], place: bool) -> Result<Vec<u8>> {
        let mut fields = Fields::new(payload);
        let mut packet = vec![if place { 0x22 } else { 0x29 }];
        if place {
            packet.push(u8::try_from(fields.int()?)?);
        }
        let id = fields.int()?;
        let entry = self.entries.get(id).context("Unknown recipe display")?;
        string(&entry.name, &mut packet);
        if place {
            packet.push(u8::from(boolean(&mut fields)?));
        }
        fields.finish()?;
        Ok(packet)
    }

    fn insert(&mut self, entry: Entry) -> Result<()> {
        ensure!(
            self.names
                .insert(entry.name.clone(), self.entries.len())
                .is_none(),
            "Duplicate recipe identifier"
        );
        self.entries.push(entry);
        Ok(())
    }

    fn ids(&self, fields: &mut Fields<'_>) -> Result<BTreeSet<usize>> {
        let count = count(fields, 16384)?;
        let mut ids = BTreeSet::new();
        for _ in 0..count {
            ids.extend(self.names.get(fields.string(32767)?).copied());
        }
        Ok(ids)
    }
}

fn item_set(input: &[usize], output: &mut Vec<u8>) {
    // A numbered holder set stores its length plus one. Zero identifies a named tag.
    varint(input.len() + 1, output);
    for &item in input {
        varint(item, output);
    }
}

fn item_display(stack: &[u8], output: &mut Vec<u8>, target: Target) -> Result<()> {
    if target < Target::Java261 {
        output.push(3);
        output.extend_from_slice(stack);
        return Ok(());
    }
    let mut fields = Fields::new(stack);
    let count = fields.int()?;
    if count == 0 {
        output.push(0);
        return fields.finish();
    }
    output.push(5);
    varint(fields.int()?, output);
    varint(count, output);
    output.extend_from_slice(fields.rest());
    Ok(())
}

fn published_item(stack: &[u8]) -> Result<Option<usize>> {
    let mut fields = Fields::new(stack);
    if fields.int()? == 0 {
        return Ok(None);
    }
    Ok(Some(fields.int()?))
}

fn count(fields: &mut Fields<'_>, limit: usize) -> Result<usize> {
    let count = fields.int()?;
    ensure!(
        count <= limit && count <= fields.rest().len(),
        "Invalid recipe list size"
    );
    Ok(count)
}

fn boolean(fields: &mut Fields<'_>) -> Result<bool> {
    let flag = fields.byte()?;
    ensure!(flag <= 1, "Invalid recipe flag");
    Ok(flag == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_recipe_serializers_used_by_a_1_21_1_server() -> Result<()> {
        let mut declaration = vec![2];
        string("minecraft:decorated_pot", &mut declaration);
        declaration.extend([22, 3]);
        string("minecraft:smithing_fixture", &mut declaration);
        declaration.extend([20, 1, 1, 1, 0, 0, 1, 1, 2, 0, 0, 1, 1, 3, 0, 0, 1, 4, 0, 0]);

        let mut book = Book::default();
        let update = book.configure(&declaration, Target::Java1216)?;
        let mut fields = Fields::new(&update);
        assert_eq!(fields.byte()?, 0x7e);
        assert_eq!(fields.int()?, 3);
        for name in ["smithing_addition", "smithing_base", "smithing_template"] {
            assert_eq!(fields.string(64)?, format!("minecraft:{name}"));
            assert_eq!(fields.int()?, 1);
            fields.int()?;
        }
        assert_eq!(fields.int()?, 0);
        fields.finish()
    }
}
