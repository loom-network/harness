use super::{App, Failure, Result};
use crate::routing::control::Network;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn files(network: &Network, owner: &str) -> Result<(PathBuf, PathBuf)> {
    if !harness_store::identifier(owner) {
        return Err(Failure::Invalid);
    }
    let path = network
        .config
        .addon_dir
        .as_ref()
        .ok_or(Failure::Invalid)?
        .join("config");
    if path.is_symlink() {
        return Err(Failure::Invalid);
    }
    let file = path.join(format!("{owner}.json"));
    let backup = path.join(format!(".{owner}.previous.json"));
    if file.is_symlink() || backup.is_symlink() {
        return Err(Failure::Invalid);
    }
    Ok((file, backup))
}

fn replace(file: &Path, data: &[u8]) -> Result<()> {
    let temporary = file.with_extension(format!("{}.tmp", Uuid::new_v4()));
    std::fs::write(&temporary, data).map_err(|_| Failure::Unavailable)?;
    if std::fs::rename(&temporary, file).is_err() {
        let _ = std::fs::remove_file(temporary);
        return Err(Failure::Unavailable);
    }
    Ok(())
}

impl App {
    pub(super) fn catalog(&self, network: &Network) -> Value {
        let mut catalog = network.extensions.catalog(network.revision);
        for addon in &mut catalog {
            let name = addon["name"].as_str().unwrap_or_default();
            let available = files(network, name).is_ok_and(|(_, backup)| backup.is_file());
            addon["rollbackAvailable"] = Value::Bool(available);
        }
        Value::Array(catalog)
    }

    pub(super) async fn settings(
        &self,
        name: &str,
        revision: u64,
        changes: Option<Map<String, Value>>,
        apply: bool,
    ) -> Result<Value> {
        let _lock = self.runtime.reload_lock.lock().await;
        let network = self.runtime.snapshot();
        if network.revision != revision {
            return Err(Failure::Conflict);
        }
        let (file, backup) = files(&network, name)?;
        let rollback = changes.is_none();
        let changes = if let Some(changes) = changes {
            changes
        } else {
            let contents = std::fs::read(&backup).map_err(|_| Failure::Conflict)?;
            serde_json::from_slice(&contents).map_err(|_| Failure::Invalid)?
        };
        let (before, after, data) = network
            .extensions
            .validate_settings(name, &changes)
            .map_err(|err| Failure::Validation(err.to_string()))?;
        let preview = json!({"before": before,"after":after,"revision":revision});
        if !apply {
            return Ok(preview);
        }
        let parent = file.parent().ok_or(Failure::Invalid)?;
        std::fs::create_dir_all(parent).map_err(|_| Failure::Unavailable)?;
        let old = if file.exists() {
            Some(std::fs::read(&file).map_err(|_| Failure::Unavailable)?)
        } else {
            None
        };
        let previous = if backup.exists() {
            Some(std::fs::read(&backup).map_err(|_| Failure::Unavailable)?)
        } else {
            None
        };
        let proposed = serde_json::to_vec_pretty(&data).map_err(|_| Failure::Invalid)?;
        let backup_bytes = serde_json::to_vec(&before).map_err(|_| Failure::Invalid)?;
        replace(&backup, &backup_bytes)?;
        let result = match replace(&file, &proposed) {
            Ok(()) => self.runtime.reload_locked().await.map_err(|_| {
                Failure::Validation("Reload failed. Previous settings restored.".into())
            }),
            Err(error) => Err(error),
        };
        match result {
            Ok(_) if rollback => Ok(Value::Null),
            Ok(next) => Ok(json!({"before":before,"after":after,"revision":next})),
            Err(error) => {
                if let Some(data) = old {
                    replace(&file, &data)?;
                } else if file.exists() {
                    std::fs::remove_file(file).map_err(|_| Failure::Unavailable)?;
                }
                if let Some(data) = previous {
                    replace(&backup, &data)?;
                } else {
                    std::fs::remove_file(backup).map_err(|_| Failure::Unavailable)?;
                }
                Err(error)
            }
        }
    }
}
