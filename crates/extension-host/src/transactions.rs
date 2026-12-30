use anyhow::{Context, Result, ensure};
use harness_extension_api::{Entry, Input, Mutation, Output};
use harness_store::{Changes, Record};

pub fn commit(input: &Input, output: &mut Output, changes: &mut Changes) -> Result<()> {
    ensure!(output.mutations.len() <= 64, "Invalid transaction");
    if output.mutations.is_empty() {
        return Ok(());
    }
    let mut entries = input.store.clone();
    for mutation in output.mutations.drain(..) {
        let key = mutation.key(input).context("Invalid storage key")?;
        match mutation {
            Mutation::Set { value, ttl, .. } => {
                ensure!(
                    ttl.is_none_or(|s| (1..=31536000).contains(&s)),
                    "Invalid TTL"
                );
                entries.insert(
                    key,
                    Entry {
                        value,
                        expires: ttl.map(|s| input.now.saturating_add(s)),
                    },
                );
            }
            Mutation::Delete { .. } => {
                entries.remove(&key);
            }
            Mutation::Increment {
                delta, min, max, ..
            } => {
                let entry = entries.entry(key).or_insert(Entry {
                    value: 0.into(),
                    expires: None,
                });
                let number = entry
                    .value
                    .as_i64()
                    .context("Expected an integer")?
                    .checked_add(delta)
                    .context("Counter overflow")?;
                ensure!(
                    min.is_none_or(|bound| number >= bound)
                        && max.is_none_or(|bound| number <= bound),
                    "Counter limit reached"
                );
                entry.value = number.into();
            }
            Mutation::Check { expected, .. } => {
                let actual = entries
                    .get(&key)
                    .map(|e| &e.value)
                    .unwrap_or(&serde_json::Value::Null);
                ensure!(*actual == expected, "Transaction conflict");
            }
        }
    }
    for (key, value) in &entries {
        if input.store.get(key) != Some(value) {
            changes.insert(
                key.clone(),
                Some(Record {
                    value: value.value.clone(),
                    expires: value.expires,
                }),
            );
        }
    }
    for key in input.store.keys() {
        if !entries.contains_key(key) {
            changes.insert(key.clone(), None);
        }
    }
    Ok(())
}
