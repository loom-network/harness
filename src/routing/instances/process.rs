use super::record::Record;
use crate::config::ManagedServer;
use crate::routing::control::Health;
use anyhow::{Context, Result, ensure};
use std::fs::{File, OpenOptions, TryLockError};
use std::process::{ExitStatus, Stdio};
use std::time::{Duration, Instant};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, Command},
    time::timeout,
};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Process {
    child: Option<Child>,
    launched: Option<Instant>,
    retry_at: Option<Instant>,
    _lease: Option<File>,
    record: Option<Record>,
    absent_since: Option<Instant>,
    idle: super::retirement::Idle,
}

impl Process {
    pub(super) fn owns_boot(&self, boot: Uuid) -> bool {
        self.child
            .as_ref()
            .is_some_and(|child| child.stdin.is_some())
            && self.record.is_some_and(|record| record.boot == Some(boot))
    }

    pub(super) async fn restart(&mut self, settings: &ManagedServer, boot: Uuid) -> Result<()> {
        self.poll(settings)?;
        ensure!(
            self.owns_boot(boot),
            "This Loom process must be restarted from its console."
        );
        let child = self.child.as_mut().expect("owned Loom child");
        let status = timeout(Duration::from_secs(35), async {
            child
                .stdin
                .as_mut()
                .expect("owned Loom input")
                .write_all(b"stop\n")
                .await?;
            child.wait().await
        })
        .await
        .context("Loom did not stop within 35 seconds.")?
        .context("Could not stop Loom gracefully.")?;
        if !status.success() {
            self.release(settings)?;
            anyhow::bail!("Loom exited with {status}. Check its logs before starting it again.");
        }
        let lease = self._lease.take().expect("owned Loom launch lease");
        *self = Self::default();
        self.launch(settings, lease)
    }

    pub(super) fn poll(&mut self, settings: &ManagedServer) -> Result<Option<ExitStatus>> {
        let Some(child) = self.child.as_mut() else {
            return Ok(None);
        };
        let status = child
            .try_wait()
            .context("Cannot read the Loom process status")?;
        if status.is_some() {
            self.release(settings)?;
        }
        Ok(status)
    }

    pub(super) fn launched(&self) -> Option<Instant> {
        self.launched
    }

    pub(super) fn can_launch(&self) -> bool {
        self.record.is_none() && self.retry_at.is_none_or(|retry| Instant::now() >= retry)
    }

    pub(super) fn retirement(
        &mut self,
        boot: Uuid,
    ) -> Option<(Uuid, &mut super::retirement::Idle)> {
        self.record
            .filter(|record| record.boot == Some(boot))
            .map(|record| (record.launch, &mut self.idle))
    }

    pub(super) fn reset_idle(&mut self) {
        self.idle.reset_observation();
    }

    fn release(&mut self, settings: &ManagedServer) -> Result<()> {
        let result = Record::clear(settings);
        *self = Self {
            retry_at: Some(Instant::now() + Duration::from_secs(2)),
            ..Self::default()
        };
        result
    }

    pub(super) fn observe(
        &mut self,
        settings: &ManagedServer,
        health: Option<&Health>,
        ports_available: impl FnOnce() -> bool,
    ) -> Result<Option<ExitStatus>> {
        let status = self.poll(settings)?;
        if let Some(health) = health {
            self.absent_since = None;
            if self.record.is_none()
                && health
                    .capabilities
                    .iter()
                    .any(|cap| cap == "instance_retirement")
            {
                self.adopt(settings, health.boot)?;
            }
            if let Some(mut confirmed) = self.record.filter(|record| record.boot.is_none()) {
                confirmed.boot = Some(health.boot);
                confirmed.write(settings)?;
                self.record = Some(confirmed);
            }
        } else if self.child.is_none() && self.record.is_some() && ports_available() {
            let since = self.absent_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(2) {
                self.release(settings)?;
            }
        } else {
            self.absent_since = None;
        }
        Ok(status)
    }

    fn adopt(&mut self, settings: &ManagedServer, boot: Uuid) -> Result<()> {
        let Some(lease) = Self::lease(settings)? else {
            return Ok(());
        };
        if let Some(record) = Record::read(settings)?
            && record.boot.is_none_or(|recorded| recorded == boot)
        {
            // Loom verifies the durable launch ID and its current boot ID before retirement.
            self.record = Some(record);
            self._lease = Some(lease);
        }
        Ok(())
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
        let record = Record::new();
        record.write(settings)?;
        let child = Command::new(&settings.executable)
            .args(&settings.arguments)
            .env("HARNESS_MANAGED_INSTANCE", record.launch.to_string())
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
                self.record = Some(record);
                self._lease = Some(lease);
                self.retry_at = None;
                Ok(())
            }
            Err(error) => {
                self.retry_at = Some(Instant::now() + Duration::from_secs(2));
                Record::clear(settings)?;
                Err(error).context("Cannot launch the managed Loom server")
            }
        }
    }
}
