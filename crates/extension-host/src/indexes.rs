use crate::documents::key;
use anyhow::{Result, ensure};
use harness_extension_api::{Document, Index};
use harness_store::{Changes, Record, Selection, Store};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn prefix(collection: &str, index: &Index, value: &Value) -> Result<String> {
    ensure!(
        harness_store::identifier(&index.field) && index.field.len() <= 32,
        "Invalid indexed field"
    );
    ensure!(
        value.is_string() || value.is_number() || value.is_boolean(),
        "Only scalar values can be indexed"
    );
    let hash = Sha256::digest(serde_json::to_vec(value)?);
    let digest = hash[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(format!("index/{collection}/{}/{digest}/", index.field))
}

fn index_key(collection: &str, index: &Index, value: &Value, id: &str) -> Result<String> {
    let mut path = prefix(collection, index, value)?;
    if !index.unique {
        path.push_str(id);
    }
    Ok(path)
}

async fn read(
    store: &Store,
    addon: &str,
    revision: i64,
    selection: Selection<'_>,
) -> Result<harness_store::Records> {
    let result = store.read(addon, selection).await?;
    ensure!(result.revision == revision, "Store changed during callback");
    Ok(result.records)
}

pub async fn lookup(
    store: &Store,
    addon: &str,
    revision: i64,
    collection: &str,
    index: &Index,
    value: &Value,
) -> Result<harness_store::Records> {
    let prefix = prefix(collection, index, value)?;
    let pointers = read(store, addon, revision, Selection::Prefix(&prefix)).await?;
    let mut keys = Vec::new();
    for pointer in pointers.into_values() {
        let id = pointer
            .value
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid model index"))?;
        keys.push(key(collection, id)?);
    }
    let mut rows = harness_store::Records::new();
    for batch in keys.chunks(256) {
        rows.extend(read(store, addon, revision, Selection::Keys(batch)).await?);
    }
    Ok(rows)
}

async fn current(
    store: &Store,
    addon: &str,
    revision: i64,
    changes: &Changes,
    path: &str,
) -> Result<Option<Record>> {
    if let Some(value) = changes.get(path) {
        return Ok(value.clone());
    }
    Ok(read(store, addon, revision, Selection::Key(path))
        .await?
        .remove(path))
}

pub async fn stage(
    store: &Store,
    addon: &str,
    revision: i64,
    now: u64,
    changes: &mut Changes,
    document: Document,
) -> Result<()> {
    let path = key(&document.collection, &document.id)?;
    ensure!(
        !document.id.is_empty() && document.indexes.len() <= 12,
        "Invalid model declaration"
    );
    ensure!(
        document.ttl.is_none_or(|ttl| (1..=31536000).contains(&ttl)),
        "Invalid document lifetime"
    );
    ensure!(
        document.value.as_ref().is_none_or(Value::is_object),
        "Expected a model object"
    );
    let previous = current(store, addon, revision, changes, &path).await?;
    ensure!(
        !document.insert || previous.as_ref().is_none_or(|row| !row.active(now)),
        "Document ID already exists"
    );
    let expires = document.ttl.map(|ttl| now.saturating_add(ttl));
    for index in &document.indexes {
        if let Some(old) = previous
            .as_ref()
            .and_then(|r| r.value.get(&index.field))
            .filter(|v| !v.is_null())
        {
            let old_path = index_key(&document.collection, index, old, &document.id)?;
            let pointer = current(store, addon, revision, changes, &old_path).await?;
            if pointer.as_ref().and_then(|row| row.value.as_str()) == Some(&document.id) {
                changes.insert(old_path, None);
            }
        }
        if let Some(value) = document
            .value
            .as_ref()
            .and_then(|v| v.get(&index.field))
            .filter(|v| !v.is_null())
        {
            let new_path = index_key(&document.collection, index, value, &document.id)?;
            if index.unique {
                let pointer = current(store, addon, revision, changes, &new_path).await?;
                ensure!(
                    pointer.is_none_or(|row| !row.active(now) || row.value == document.id),
                    "Duplicate unique field {}",
                    index.field
                );
            }
            changes.insert(
                new_path,
                Some(Record {
                    value: Value::String(document.id.clone()),
                    expires,
                }),
            );
        }
    }
    changes.insert(path, document.value.map(|value| Record { value, expires }));
    Ok(())
}
