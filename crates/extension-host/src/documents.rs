use anyhow::{Context, Result, ensure};
use harness_extension_api::{Input, Output, Query, Reader};
use harness_store::{Changes, Selection, Store};
use serde_json::Value;
use std::{
    cmp::Ordering,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering as AtomicOrdering},
    },
};

pub(super) fn key(collection: &str, id: &str) -> Result<String> {
    ensure!(harness_store::identifier(collection), "Invalid model name");
    ensure!(
        id.len() <= 96
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c)),
        "Invalid model ID"
    );
    Ok(format!("document/{collection}/{id}"))
}

fn compare(left: &Value, right: &Value) -> Ordering {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a
            .as_f64()
            .partial_cmp(&b.as_f64())
            .unwrap_or(Ordering::Equal),
        (Value::String(a), Value::String(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        _ if left == right => Ordering::Equal,
        _ => left.to_string().cmp(&right.to_string()),
    }
}

fn matches(document: &Value, filter: &serde_json::Map<String, Value>) -> Result<bool> {
    for (field, required) in filter {
        let Some(value) = document.get(field) else {
            return Ok(false);
        };
        if let Some(options) = required
            .as_object()
            .filter(|map| map.keys().any(|key| key.starts_with('$')))
        {
            for (operator, bound) in options {
                let matched = match operator.as_str() {
                    "$eq" => value == bound,
                    "$ne" => value != bound,
                    "$gt" => compare(value, bound).is_gt(),
                    "$gte" => !compare(value, bound).is_lt(),
                    "$lt" => compare(value, bound).is_lt(),
                    "$lte" => !compare(value, bound).is_gt(),
                    "$in" => bound
                        .as_array()
                        .context("Expected an array")?
                        .contains(value),
                    _ => anyhow::bail!("Invalid model filter"),
                };
                if !matched {
                    return Ok(false);
                }
            }
        } else if value != required {
            return Ok(false);
        }
    }
    Ok(true)
}

async fn query(
    store: &Store,
    addon: &str,
    revision: i64,
    now: u64,
    request: Query,
) -> Result<String> {
    let limit = request.limit.unwrap_or(50);
    ensure!(
        (1..=256).contains(&limit) && request.offset <= 1000000 && request.filter.len() <= 32,
        "Invalid query bounds"
    );
    let path = key(
        &request.collection,
        request.id.as_deref().unwrap_or_default(),
    )?;
    let selection = match &request.id {
        Some(id) => {
            ensure!(!id.is_empty(), "Empty model ID");
            Selection::Key(&path)
        }
        None => Selection::Prefix(&path),
    };
    let indexed = request.indexes.iter().find_map(|index| {
        let value = request.filter.get(&index.field)?;
        (!value.is_object() && !value.is_array() && !value.is_null()).then_some((index, value))
    });
    let records = if let Some(ids) = request.ids {
        ensure!(
            ids.len() <= 256 && request.id.is_none(),
            "Invalid relation query"
        );
        let mut keys = Vec::new();
        for id in ids {
            ensure!(!id.is_empty(), "Empty model ID");
            keys.push(key(&request.collection, &id)?);
        }
        let snapshot = store.read(addon, Selection::Keys(&keys)).await?;
        ensure!(
            snapshot.revision == revision,
            "Store changed during callback"
        );
        snapshot.records
    } else if request.id.is_none()
        && let Some((index, value)) = indexed
    {
        super::indexes::lookup(store, addon, revision, &request.collection, index, value).await?
    } else {
        let snapshot = store.read(addon, selection).await?;
        ensure!(
            snapshot.revision == revision,
            "Store changed during callback"
        );
        snapshot.records
    };
    let mut rows = Vec::new();
    for record in records.into_values() {
        if record.active(now) && matches(&record.value, &request.filter)? {
            rows.push(record.value);
        }
    }
    if request.count {
        return Ok(rows.len().to_string());
    }
    if let Some(sort) = request.sort {
        rows.sort_by(|a, b| {
            let order = compare(&a[&sort], &b[&sort]);
            if request.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
    let result = serde_json::to_string(
        &rows
            .into_iter()
            .skip(request.offset)
            .take(limit)
            .collect::<Vec<_>>(),
    )?;
    ensure!(
        result.len() <= 65536,
        "Query response too large. Use a smaller page."
    );
    Ok(result)
}

pub fn reader(store: Store, addon: &str, revision: i64, now: u64) -> Reader {
    let name = addon.to_owned();
    let runtime = tokio::runtime::Handle::current();
    let requests = AtomicUsize::new(0);
    Arc::new(move |text| {
        if requests.fetch_add(1, AtomicOrdering::Relaxed) >= 32 || text.len() > 16384 {
            return Err("Query budget exceeded".into());
        }
        let request = serde_json::from_str(text).map_err(|e| e.to_string())?;
        runtime
            .block_on(query(&store, &name, revision, now, request))
            .map_err(|e| e.to_string())
    })
}

pub async fn commit(
    store: &Store,
    addon: &str,
    revision: i64,
    input: &Input,
    output: &mut Output,
    changes: &mut Changes,
) -> Result<()> {
    ensure!(output.documents.len() <= 64, "Too many document operations");
    for document in output.documents.drain(..) {
        super::indexes::stage(store, addon, revision, input.now, changes, document).await?;
    }
    Ok(())
}
