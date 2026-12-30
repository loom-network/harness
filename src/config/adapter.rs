use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Adapter {
    #[default]
    Loom,
    Paper,
    Fabric,
}

impl Adapter {
    pub(super) fn validate(self, secret: Option<&str>, control_secret: &str) -> Result<()> {
        if self == Self::Paper {
            ensure!(
                secret.is_some_and(|secret| (32..=128).contains(&secret.len())
                    && secret
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                    && secret != control_secret),
                "Paper requires a separate forwarding secret"
            );
        } else {
            ensure!(
                secret.is_none(),
                "The forwarding secret is specific to the Paper adapter"
            );
        }
        Ok(())
    }
}
