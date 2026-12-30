use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ManagedServer {
    pub executable: PathBuf,
    #[serde(default)]
    pub arguments: Vec<String>,
    pub directory: PathBuf,
    #[serde(default = "startup_seconds")]
    pub startup_seconds: u64,
    #[serde(default = "idle_seconds")]
    pub idle_seconds: u64,
}

impl ManagedServer {
    pub(super) fn resolve(&mut self, base: &Path) {
        if self.executable.is_relative() && self.executable.components().count() > 1 {
            self.executable = base.join(&self.executable);
        }
        if !self.directory.as_os_str().is_empty() && self.directory.is_relative() {
            self.directory = base.join(&self.directory);
        }
    }

    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            !self.executable.as_os_str().is_empty(),
            "An on-demand server needs an executable"
        );
        ensure!(
            !self.directory.as_os_str().is_empty(),
            "An on-demand server needs a working directory"
        );
        ensure!(
            self.startup_seconds > 0,
            "The startup deadline must be positive"
        );
        Ok(())
    }

    pub(crate) fn startup_timeout(&self) -> Duration {
        Duration::from_secs(self.startup_seconds)
    }

    pub(crate) fn idle_timeout(&self) -> Option<Duration> {
        (self.idle_seconds != 0).then(|| Duration::from_secs(self.idle_seconds))
    }
}

fn startup_seconds() -> u64 {
    90
}

fn idle_seconds() -> u64 {
    300
}
