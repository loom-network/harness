use super::{Record, Trace};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Eligibility {
    Eligible,
    UnknownRoute,
    CurrentServer,
    PermissionDenied,
    NoFreshHealth,
    Warming,
    Draining,
    Full,
    NoSpawn,
    StateProfileMismatch,
    ReconnectRequired,
    MissingChannel,
}

#[derive(Clone, Serialize)]
pub(crate) struct Consideration {
    pub(crate) server: String,
    pub(crate) tier: usize,
    pub(crate) eligibility: Eligibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) score: Option<f64>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Prepared,
    Rejected,
    TimedOut,
}

#[derive(Clone, Serialize)]
pub(crate) struct Attempt {
    server: String,
    stage: &'static str,
    outcome: Outcome,
}

impl Record {
    pub(crate) fn metric_backend(&self) -> &str {
        if !self.destination.is_empty() {
            return &self.destination;
        }
        if let Some(attempt) = self.attempts.last() {
            return &attempt.server;
        }
        self.candidates
            .iter()
            .find(|entry| {
                entry.server == self.requested
                    && !matches!(entry.eligibility, Eligibility::UnknownRoute)
            })
            .map_or("", |entry| &entry.server)
    }
}

impl Trace {
    pub(crate) fn considered(&mut self, consideration: Consideration) {
        let record = self.record.as_mut().unwrap();
        if record.candidates.len() < 256 {
            record.candidates.push(consideration);
        } else {
            record.omitted_events += 1;
        }
    }

    pub(crate) fn exclude(&mut self, server: &str, eligibility: Eligibility) {
        if let Some(consideration) = self
            .record
            .as_mut()
            .unwrap()
            .candidates
            .iter_mut()
            .rev()
            .find(|entry| entry.server == server)
        {
            consideration.eligibility = eligibility;
        }
    }

    pub(crate) fn attempt(&mut self, server: &str, outcome: Outcome) {
        let record = self.record.as_mut().unwrap();
        if record.attempts.len() < 256 {
            record.attempts.push(Attempt {
                server: server.into(),
                stage: self.name,
                outcome,
            });
        } else {
            record.omitted_events += 1;
        }
    }
}
