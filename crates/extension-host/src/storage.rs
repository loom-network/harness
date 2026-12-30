use anyhow::{Context, Result, ensure};
use harness_extension_api::{Entry, Event, Extension, Input, Output};
use harness_store::{Changes, Record, Selection, Store};
use std::{collections::BTreeMap, path::Path, time::Instant};

const STATE: &str = "@state";

pub async fn import(store: &Store, addon: &str, path: Option<&Path>) -> Result<bool> {
    let Some(path) = path else {
        return Ok(false);
    };
    if !path.try_exists()? || store.read(addon, Selection::Key(STATE)).await?.revision != 0 {
        return Ok(false);
    }
    ensure!(
        path.is_file() && !path.is_symlink() && path.metadata()?.len() <= 65536,
        "Invalid legacy addon file"
    );
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)
        .with_context(|| format!("Invalid legacy store for {addon}"))?;
    let mut changes = Changes::new();
    if let Some(object) = data.as_object_mut()
        && let Some(raw) = object.remove("_harness_store")
    {
        let entries: BTreeMap<String, Entry> = serde_json::from_value(raw)?;
        for (key, entry) in entries {
            ensure!(
                key.starts_with("player/")
                    || key.starts_with("network/")
                    || key.starts_with("server/"),
                "Invalid legacy record"
            );
            changes.insert(
                key,
                Some(Record {
                    value: entry.value,
                    expires: entry.expires,
                }),
            );
        }
    }
    if !data.as_object().is_some_and(|object| object.is_empty()) {
        changes.insert(STATE.into(), Some(Record::permanent(data)));
    }
    if changes.is_empty() {
        return Ok(false);
    }
    store.commit(addon, 0, &changes).await?;
    Ok(true)
}

pub fn call(
    store: Option<Store>,
    addon: &str,
    handler: &dyn Extension,
    mut input: Input,
    deadline: Instant,
) -> Result<Output> {
    let Some(store) = store else {
        let output = handler.handle(&input).map_err(|e| anyhow::anyhow!(e))?;
        ensure!(
            output.state.is_none() && output.mutations.is_empty() && output.documents.is_empty(),
            "Storage not granted"
        );
        return Ok(output);
    };
    let _lock = store.lock(addon, deadline)?;
    ensure!(Instant::now() < deadline, "Addon transaction expired");
    let runtime = tokio::runtime::Handle::current();
    let snapshot = runtime.block_on(store.read(addon, Selection::Legacy))?;
    let mut changes = Changes::new();
    for (key, value) in snapshot.records {
        if key == STATE {
            input.state = Some(value.value);
        } else if value.active(input.now) {
            input.store.insert(
                key,
                Entry {
                    value: value.value,
                    expires: value.expires,
                },
            );
        } else {
            changes.insert(key, None);
        }
    }
    let reader = super::documents::reader(store.clone(), addon, snapshot.revision, input.now);
    let mut output = handler
        .handle_with_store(&input, reader)
        .map_err(|e| anyhow::anyhow!(e))?;
    if input.event == Event::Resolve {
        output.state = None;
        output.mutations.clear();
        output.documents.clear();
        return Ok(output);
    }
    if let Some(data) = output.state.take()
        && input.state.as_ref() != Some(&data)
    {
        changes.insert(STATE.into(), Some(Record::permanent(data)));
    }
    super::transactions::commit(&input, &mut output, &mut changes)?;
    runtime.block_on(super::documents::commit(
        &store,
        addon,
        snapshot.revision,
        &input,
        &mut output,
        &mut changes,
    ))?;
    if !changes.is_empty() {
        ensure!(Instant::now() < deadline, "Addon transaction expired");
        runtime.block_on(store.commit(addon, snapshot.revision, &changes))?;
    }
    Ok(output)
}
