mod disk;
mod handoff;
mod postgres;
mod queue;
mod relay;
pub use handoff::{HandoffChange, HandoffEndpoint, HandoffRoute};
pub use queue::{QueueChange, QueuePosition};
mod state;
pub use relay::Notice;
#[cfg(test)]
mod queue_test;
#[cfg(test)]
mod tests;

pub use disk::Authority;
pub use postgres::{PostgresAuthority, StorageUnavailable, valid_namespace};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Identity {
    pub player: Uuid,
    pub session: Uuid,
    pub proxy: Uuid,
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    Probe,
    Claim {
        id: Identity,
        name: String,
    },
    Heartbeat {
        id: Identity,
        server: String,
    },
    Release {
        id: Identity,
    },
    Handoff {
        id: Identity,
        change: HandoffChange,
    },
    Queue {
        id: Identity,
        change: QueueChange,
    },
    Moderate {
        operator: String,
        player: Uuid,
        command: String,
        argument: String,
        seconds: u64,
    },
    Broadcast {
        id: Identity,
        notice: Notice,
    },
    JobBroadcast {
        key: String,
        second: u64,
        notice: Notice,
    },
    Job {
        key: String,
        second: u64,
    },
    List,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Presence {
    pub id: Identity,
    pub server: String,
    pub name: String,
    pub generation: u64,
    pub expires: u64,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Reply {
    pub generation: u64,
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<HandoffRoute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<QueuePosition>,
    pub muted: bool,
    pub denied: Option<String>,
    pub online: Vec<Presence>,
    #[serde(default)]
    pub notices: Vec<Notice>,
    #[serde(default)]
    pub queued: usize,
    #[serde(default)]
    pub claimed: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Account {
    generation: u64,
    last_server: Option<String>,
    ban_until: u64,
    mute_until: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Audit {
    time: u64,
    operator: String,
    player: Uuid,
    action: String,
    argument: String,
    expires: u64,
}
