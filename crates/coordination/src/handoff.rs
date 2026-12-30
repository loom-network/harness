use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use uuid::Uuid;

/// The exact admission associated with a handoff, without player credentials.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HandoffEndpoint {
    pub server: String,
    pub address: SocketAddr,
    pub control: SocketAddr,
    pub boot: Uuid,
    pub ticket: Uuid,
    pub trace_id: Uuid,
    pub session: Uuid,
    pub generation: u64,
}

/// The authoritative destination and any admission that has only been prepared.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct HandoffRoute {
    pub active: Option<HandoffEndpoint>,
    pub pending: Option<HandoffEndpoint>,
}

/// Conditional changes made by the proxy that owns the player's current session.
#[derive(Deserialize, Serialize)]
pub enum HandoffChange {
    Read,
    Begin(HandoffEndpoint),
    Commit(Uuid),
    Cancel(Uuid),
    Forget(Uuid),
}

impl HandoffRoute {
    pub(crate) fn ensure_session(&self, session: Uuid, change: &HandoffChange) -> Result<()> {
        let endpoint = match change {
            HandoffChange::Begin(endpoint) => Some(endpoint),
            HandoffChange::Commit(ticket) => [&self.pending, &self.active]
                .into_iter()
                .flatten()
                .find(|endpoint| endpoint.ticket == *ticket),
            _ => None,
        };
        ensure!(
            endpoint.is_none_or(|endpoint| endpoint.session == session),
            "Admission belongs to another session"
        );
        Ok(())
    }

    pub fn apply(&mut self, change: HandoffChange) -> Result<()> {
        match change {
            HandoffChange::Read => {}
            HandoffChange::Begin(endpoint) => {
                if self.active.as_ref() == Some(&endpoint)
                    || self.pending.as_ref() == Some(&endpoint)
                {
                    return Ok(());
                }
                ensure!(
                    !contains(&self.active, endpoint.ticket),
                    "The active admission changed"
                );
                ensure!(self.pending.is_none(), "An admission is already pending");
                self.pending = Some(endpoint);
            }
            HandoffChange::Commit(ticket) => {
                if contains(&self.active, ticket) {
                    return Ok(());
                }
                ensure!(
                    contains(&self.pending, ticket),
                    "The pending admission changed"
                );
                self.active = self.pending.take();
            }
            HandoffChange::Cancel(ticket) => {
                if contains(&self.pending, ticket) {
                    self.pending = None;
                }
            }
            HandoffChange::Forget(ticket) => {
                if self.is_settled_at(ticket) {
                    self.active = None;
                }
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_none() && self.pending.is_none()
    }

    pub fn is_settled_at(&self, ticket: Uuid) -> bool {
        self.pending.is_none() && contains(&self.active, ticket)
    }
}

fn contains(endpoint: &Option<HandoffEndpoint>, ticket: Uuid) -> bool {
    endpoint
        .as_ref()
        .is_some_and(|entry| entry.ticket == ticket)
}
