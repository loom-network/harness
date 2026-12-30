use crate::{Provider, Store};
use anyhow::{Result, ensure};
use std::fs::{File, OpenOptions, TryLockError};
use std::time::{Duration, Instant};

impl Store {
    /// Keep a local SQLite callback atomic across proxy processes and reloads.
    /// The OS releases the lock with the file handle, including on process exit.
    pub fn lock(&self, addon: &str, deadline: Instant) -> Result<Option<File>> {
        if self.config.provider != Provider::Sqlite {
            return Ok(None);
        }
        let namespace = self.namespace(addon)?;
        let file = self.config.file();
        let path = file.with_extension(format!("{}.lock", namespace.replace('/', ".")));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let guard = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        loop {
            ensure!(Instant::now() < deadline, "Storage transaction timed out");
            match guard.try_lock() {
                Ok(()) => return Ok(Some(guard)),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(2)),
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        }
    }
}
