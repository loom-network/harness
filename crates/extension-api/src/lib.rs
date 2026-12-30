//! Versioned, detached inputs and bounded requests for Harness extensions.

mod audience;
mod channel;
mod directory;
mod documents;
pub use channel::{Publication, valid_topic};
pub use documents::{Document, Index, Query, Reader};
mod jobs;
mod storage;
mod world;
pub use audience::{Audience, Broadcast};
pub use directory::{Directory, PlayerInfo, ServerInfo, Settings};
pub use harness_ui::{Effect, Interaction};
pub use jobs::{Call, Timer};
use serde::{Deserialize, Serialize};
pub use storage::{Entry, Mutation, Scope};
use uuid::Uuid;
pub use world::{Operation, WorldRequest};

pub const VERSION: u8 = 1;
/// Runtime error returned when a handler exceeds its execution budget.
pub const DEADLINE_EXCEEDED: &str = "Addon deadline exceeded";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Login,
    Joined,
    Command,
    Resolve,
    Switch,
    Switched,
    Tick,
    TransferReady,
    TransferCancelled,
    Delivered,
    Disconnect,
    MenuClick,
    MenuClose,
    FormSubmit,
    FormCancel,
    PackStatus,
    BroadcastReceipt,
    Timer,
    Service,
    ServiceReply,
    PermissionsChanged,
    DisplayClick,
    WorldResult,
    HttpResult,
    Chat,
    CommandInput,
    Kick,
    TransferFailed,
    ServerChanged,
    Channel,
    Presence,
    ServerTimer,
    WebRequest,
    WebResult,
    WebPage,
    CommandDenied,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Input {
    pub version: u8,
    pub now: u64,
    pub event_id: Uuid,
    pub state: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub store: std::collections::BTreeMap<String, Entry>,
    pub event: Event,
    pub player: Uuid,
    pub session: Uuid,
    pub name: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub lang: harness_ui::lang::Entries,
    pub server: String,
    pub argument: String,
    #[serde(default)]
    pub path: Vec<String>,
    pub arguments: serde_json::Value,
    pub permissions: Vec<String>,
    pub targets: Vec<Target>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Directory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Target {
    pub server: String,
    pub slots: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
    Progress,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub players: Option<std::collections::BTreeMap<String, Uuid>>,
    pub party: Vec<Uuid>,
    pub suggestions: std::collections::BTreeMap<String, Vec<String>>,
    pub tooltips: std::collections::BTreeMap<String, harness_ui::Text>,
    pub result: Option<i32>,
    pub state: Option<serde_json::Value>,
    pub notice: Option<harness_ui::Text>,
    pub tone: Option<Tone>,
    pub route: Option<String>,
    pub deny: Option<String>,
    pub messages: Vec<harness_ui::Text>,
    pub deliveries: Vec<Delivery>,
    pub transfer: Option<Transfer>,
    #[serde(skip)]
    pub transfer_owner: Option<String>,
    pub effects: Vec<Effect>,
    pub broadcasts: Vec<Broadcast>,
    pub calls: Vec<Call>,
    pub publish: Vec<Publication>,
    #[serde(skip)]
    pub publications: Vec<(String, Publication)>,
    pub world: Vec<WorldRequest>,
    pub http: Vec<HttpRequest>,
    #[serde(skip)]
    pub http_requests: Vec<(String, HttpRequest)>,
    #[serde(skip)]
    pub world_requests: Vec<(String, WorldRequest)>,
    pub mutations: Vec<Mutation>,
    pub documents: Vec<Document>,
    pub reply: Option<serde_json::Value>,
    pub timers: Vec<Timer>,
    #[serde(skip)]
    pub scheduled: Vec<(String, Timer)>,
    #[serde(skip)]
    pub invocations: Vec<(String, Call)>,
    #[serde(skip)]
    pub outgoing: Vec<(String, Broadcast)>,
    #[serde(skip)]
    pub presentation: Vec<Presentation>,
}

#[derive(Clone)]
pub struct Presentation {
    pub assets: Option<std::path::PathBuf>,
    pub owner: String,
    pub effect: Effect,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct HttpRequest {
    pub id: String,
    pub endpoint: String,
    pub body: Option<serde_json::Value>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Delivery {
    pub id: Uuid,
    pub message: harness_ui::Text,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Transfer {
    pub id: Uuid,
    pub server: String,
    pub committed: bool,
}

/// Extension handlers receive copies. The host validates outputs before applying them.
pub trait Extension: Send + Sync + 'static {
    fn deadline(&self) -> std::time::Duration {
        std::time::Duration::from_millis(200)
    }

    fn handle(&self, event: &Input) -> Result<Output, String>;

    fn handle_with_store(&self, event: &Input, _reader: Reader) -> Result<Output, String> {
        self.handle(event)
    }
}
