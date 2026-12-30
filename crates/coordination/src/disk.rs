use crate::state::{Change, Ledger, Snapshot};
use crate::{Reply, Request};
use anyhow::{Context, Result};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct Authority {
    snapshot: Snapshot,
    path: PathBuf,
    _lock: File,
}

impl Authority {
    pub fn open(path: &Path) -> Result<Self> {
        Self::try_open(path)?.context("Coordinator already running")
    }

    pub fn try_open(path: &Path) -> Result<Option<Self>> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => {
                return Err(error).context("Locking coordinator state");
            }
        }
        let state = match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)?,
            Err(error) if error.kind() == ErrorKind::NotFound => Ledger::default(),
            Err(error) => return Err(error.into()),
        };
        let mut snapshot = Snapshot::default();
        snapshot.state = state;
        Ok(Some(Self {
            snapshot,
            path: path.into(),
            _lock: lock,
        }))
    }

    pub fn execute(&mut self, request: Request, now: u64) -> Result<Reply> {
        let mut next = self.snapshot.clone();
        let (reply, change) = next.apply(request, now)?;
        if matches!(change, Change::Ledger) {
            self.commit(&next.state)?;
        }
        if !matches!(change, Change::None) {
            self.snapshot = next;
        }
        Ok(reply)
    }

    fn commit(&self, ledger: &Ledger) -> Result<()> {
        let contents = serde_json::to_vec(ledger)?;
        let temp = self.path.with_extension(format!("{}.tmp", Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let written = file.write_all(&contents).and_then(|()| file.sync_all());
        drop(file);
        let result = written.and_then(|()| fs::rename(&temp, &self.path));
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result.context("Persisting coordinator state")
    }
}
