use crate::config::ManagedServer;
use anyhow::{Context, Result};
use std::fs::{File, OpenOptions, TryLockError};
use std::process::{ExitStatus, Stdio};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

#[derive(Default)]
pub(super) struct Process {
    child: Option<Child>,
    launched: Option<Instant>,
    retry_at: Option<Instant>,
    _lease: Option<File>,
}

impl Process {
    pub(super) fn poll(&mut self) -> Result<Option<ExitStatus>> {
        let Some(child) = self.child.as_mut() else {
            return Ok(None);
        };
        let status = child
            .try_wait()
            .context("Cannot read the Loom process status")?;
        if status.is_some() {
            *self = Self {
                retry_at: Some(Instant::now() + Duration::from_secs(2)),
                ..Self::default()
            };
        }
        Ok(status)
    }

    pub(super) fn launched(&self) -> Option<Instant> {
        self.launched
    }

    pub(super) fn can_launch(&self) -> bool {
        self.child.is_none() && self.retry_at.is_none_or(|retry| Instant::now() >= retry)
    }

    pub(super) fn lease(settings: &ManagedServer) -> Result<Option<File>> {
        let lease = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(settings.directory.join(".harness-launch.lock"))
            .context("Cannot open the managed Loom directory lock")?;
        match lease.try_lock() {
            Ok(()) => Ok(Some(lease)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error).context("Cannot lock the Loom directory"),
        }
    }

    pub(super) fn launch(&mut self, settings: &ManagedServer, lease: File) -> Result<()> {
        let child = Command::new(&settings.executable)
            .args(&settings.arguments)
            .current_dir(&settings.directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn();
        match child {
            Ok(child) => {
                let now = Instant::now();
                self.child = Some(child);
                self.launched = Some(now);
                self._lease = Some(lease);
                self.retry_at = None;
                Ok(())
            }
            Err(error) => {
                self.retry_at = Some(Instant::now() + Duration::from_secs(2));
                Err(error).context("Cannot launch the managed Loom server")
            }
        }
    }
}
