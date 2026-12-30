use crate::config::ManagedServer;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const FILE: &str = ".harness-instance.json";

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Record {
    pub(super) launch: Uuid,
    pub(super) boot: Option<Uuid>,
    started_at: u64,
}

impl Record {
    pub(super) fn new() -> Self {
        Self {
            launch: Uuid::new_v4(),
            boot: None,
            started_at: now(),
        }
    }

    pub(super) fn read(settings: &ManagedServer) -> Result<Option<Self>> {
        match fs::read(settings.directory.join(FILE)) {
            Ok(contents) => Ok(Some(serde_json::from_slice(&contents)?)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).context("Cannot read the managed Loom launch record"),
        }
    }

    pub(super) fn write(self, settings: &ManagedServer) -> Result<()> {
        let path = settings.directory.join(FILE);
        let temp = settings
            .directory
            .join(format!("{FILE}.{}.tmp", Uuid::new_v4()));
        let written = (|| -> Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            file.write_all(&serde_json::to_vec(&self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)?;
            #[cfg(unix)]
            fs::File::open(&settings.directory)?.sync_all()?;
            Ok(())
        })();
        if written.is_err() {
            let _ = fs::remove_file(temp);
        }
        written.context("Cannot persist the managed Loom launch record")
    }

    pub(super) fn clear(settings: &ManagedServer) -> Result<()> {
        match fs::remove_file(settings.directory.join(FILE)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error).context("Cannot clear the managed Loom launch record"),
        }
    }

    pub(super) fn warming(self, settings: &ManagedServer) -> bool {
        self.boot.is_none() && now().saturating_sub(self.started_at) < settings.startup_seconds
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
