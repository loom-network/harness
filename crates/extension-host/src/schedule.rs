use super::Extensions;
use anyhow::{Result, ensure};
use chrono::{DateTime, Utc};
use croner::Cron;
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub id: String,
    pub server: Option<String>,
    #[serde(default)]
    pub distributed: bool,
    pub cron: Option<String>,
    pub every_seconds: Option<u64>,
}

impl Job {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            harness_extension_api::valid_topic(&self.id),
            "Invalid job name"
        );
        ensure!(
            self.server
                .as_ref()
                .is_none_or(|s| !s.is_empty() && s.len() <= 32),
            "Invalid job server"
        );
        match (&self.cron, self.every_seconds) {
            (Some(expression), None) => {
                ensure!(expression.len() <= 96, "Cron expression too long");
                expression.parse::<Cron>()?;
            }
            (None, Some(seconds)) => {
                ensure!((1..=86400).contains(&seconds), "Invalid job interval")
            }
            _ => anyhow::bail!("Expected a cron expression or interval"),
        }
        Ok(())
    }

    pub fn due(&self, now: u64) -> bool {
        if let Some(period) = self.every_seconds {
            return now.is_multiple_of(period);
        }
        self.cron
            .as_ref()
            .and_then(|text| text.parse::<Cron>().ok())
            .zip(DateTime::<Utc>::from_timestamp(now as i64, 0))
            .is_some_and(|(cron, time)| cron.is_time_matching(&time).unwrap_or(false))
    }
}

impl Extensions {
    pub fn jobs(&self) -> Vec<(String, Job)> {
        self.plugins
            .iter()
            .flat_map(|plugin| {
                plugin
                    .descriptor
                    .jobs
                    .iter()
                    .cloned()
                    .map(|job| (plugin.descriptor.name.clone(), job))
            })
            .collect()
    }
}

#[test]
fn cron_is_evaluated_in_utc() {
    let job = Job {
        id: "minute".into(),
        server: None,
        distributed: false,
        cron: Some("*/5 * * * *".into()),
        every_seconds: None,
    };
    job.validate().unwrap();
    assert!(job.due(300));
    assert!(!job.due(301));
    assert!(!job.due(360));
}
