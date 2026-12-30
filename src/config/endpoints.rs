use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub addon: String,
    pub url: String,
    #[serde(default)]
    pub post: bool,
}

impl Endpoint {
    pub(super) fn validate(&self, offline: bool) -> Result<()> {
        let url = reqwest::Url::parse(&self.url)?;
        let local = offline && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
        ensure!(
            (url.scheme() == "https" || (local && url.scheme() == "http"))
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.fragment().is_none()
                && !self.addon.is_empty(),
            "Invalid addon HTTP endpoint"
        );
        Ok(())
    }
}
