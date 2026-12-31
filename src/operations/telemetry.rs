mod denials;
mod history;
mod permissions;
pub(crate) mod routing;
use crate::operations::metrics::Metrics;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_PLAYERS: usize = 512;
const PER_PLAYER: usize = 32;
const RECENT_TRACES: usize = 2048;

#[derive(Clone, Serialize)]
pub struct SessionInfo {
    pub player: Uuid,
    pub name: String,
    pub server: String,
    pub queue: usize,
    #[serde(skip)]
    pub info: harness_extension_api::PlayerInfo,
    #[serde(skip)]
    admission: crate::routing::control::Admission,
    #[serde(skip)]
    permissions: Option<(Instant, std::collections::BTreeSet<String>)>,
}

#[derive(Serialize, Clone)]
pub struct Stage {
    name: &'static str,
    ms: f64,
}

#[derive(Serialize, Clone)]
pub struct Record {
    pub trace_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovered_from: Option<Uuid>,
    pub revision: u64,
    pub time_ms: u64,
    pub kind: &'static str,
    pub protocol: Option<u32>,
    pub source: String,
    pub requested: String,
    pub routes: Vec<String>,
    pub destination: String,
    pub reason: String,
    pub success: bool,
    pub elapsed_ms: f64,
    pub stages: Vec<Stage>,
    pub candidates: Vec<routing::Consideration>,
    pub attempts: Vec<routing::Attempt>,
    #[serde(skip_serializing_if = "is_zero")]
    omitted_events: usize,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Default)]
struct State {
    sessions: HashMap<Uuid, SessionInfo>,
    history: HashMap<Uuid, VecDeque<Arc<Record>>>,
    traces: VecDeque<Arc<Record>>,
    denied: HashMap<Uuid, VecDeque<denials::Denial>>,
    metrics: Metrics,
}

#[derive(Default, Clone)]
pub struct Telemetry(Arc<Mutex<State>>);

pub struct Trace {
    owner: Telemetry,
    player: Option<Uuid>,
    started: Instant,
    stage: Instant,
    name: &'static str,
    record: Option<Record>,
}

impl Telemetry {
    pub fn begin(&self, revision: u64, kind: &'static str, source: &str) -> Trace {
        let now = Instant::now();
        Trace {
            owner: self.clone(),
            player: None,
            started: now,
            stage: now,
            name: if kind == "login" {
                "authentication"
            } else {
                "routing"
            },
            record: Some(Record {
                trace_id: Uuid::new_v4(),
                recovered_from: None,
                revision,
                time_ms: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
                kind,
                protocol: None,
                source: source.into(),
                requested: String::new(),
                routes: Vec::new(),
                destination: String::new(),
                reason: String::new(),
                success: false,
                elapsed_ms: 0.0,
                stages: Vec::new(),
                candidates: Vec::new(),
                attempts: Vec::new(),
                omitted_events: 0,
            }),
        }
    }

    pub fn connect(
        &self,
        player: &crate::routing::backend::Player,
        backend: &crate::protocol::configuration::Backend,
    ) {
        let id = player.profile.player;
        let skin = player
            .profile
            .properties
            .iter()
            .find(|p| p.name == "textures")
            .map(|p| harness_ui::Profile {
                uuid: Some(id),
                name: Some(player.profile.name.clone()),
                texture: Some(p.value.clone()),
                signature: p.signature.clone(),
            });
        let info = harness_extension_api::PlayerInfo {
            id,
            name: player.profile.name.clone(),
            server: backend.id.clone(),
            session: player.session,
            previous_server: player.previous_server.clone(),
            locale: player.locale.clone(),
            skin,
            region: backend.admission.region,
        };
        let mut state = self.0.lock().unwrap();
        let queue = state.sessions.get(&id).map_or(0, |s| s.queue);
        let ticket = backend.admission.ticket;
        let permissions = state
            .sessions
            .get(&id)
            .filter(|session| session.admission.ticket == ticket)
            .and_then(|session| session.permissions.clone());
        state.sessions.insert(
            id,
            SessionInfo {
                player: id,
                name: info.name.clone(),
                server: info.server.clone(),
                queue,
                admission: backend.admission.clone(),
                permissions,
                info,
            },
        );
    }

    pub fn queue(&self, player: Uuid, depth: usize) {
        if let Some(session) = self.0.lock().unwrap().sessions.get_mut(&player) {
            session.queue = depth;
        }
    }

    pub fn disconnect(&self, player: Uuid) {
        let mut state = self.0.lock().unwrap();
        state.sessions.remove(&player);
    }

    pub fn region(&self, player: Uuid) -> Option<i64> {
        self.0
            .lock()
            .unwrap()
            .sessions
            .get(&player)
            .map(|s| s.info.region)
    }

    pub fn server(&self, player: Uuid) -> String {
        self.0
            .lock()
            .unwrap()
            .sessions
            .get(&player)
            .map(|s| s.server.clone())
            .unwrap_or_default()
    }

    pub fn players(&self) -> std::collections::BTreeMap<String, Uuid> {
        self.0
            .lock()
            .unwrap()
            .sessions
            .values()
            .map(|s| (s.name.clone(), s.player))
            .collect()
    }
    pub fn sessions(&self) -> Vec<SessionInfo> {
        let mut sessions: Vec<_> = self.0.lock().unwrap().sessions.values().cloned().collect();
        sessions.sort_by(|a, b| a.name.cmp(&b.name));
        sessions
    }

    pub(crate) fn session_count(&self) -> usize {
        self.0.lock().unwrap().sessions.len()
    }

    pub fn history(&self, player: Uuid) -> Vec<Record> {
        self.0
            .lock()
            .unwrap()
            .history
            .get(&player)
            .into_iter()
            .flatten()
            .rev()
            .map(|record| record.as_ref().clone())
            .collect()
    }

    pub(crate) fn trace(&self, id: Uuid) -> Option<Arc<Record>> {
        self.0
            .lock()
            .unwrap()
            .traces
            .iter()
            .rev()
            .find(|record| record.trace_id == id)
            .cloned()
    }

    pub fn metrics(&self) -> String {
        let state = self.0.lock().unwrap();
        state.metrics.render(
            state.sessions.len(),
            state.sessions.values().map(|s| s.queue).sum(),
        )
    }

    pub fn admission(&self, success: bool) {
        self.0.lock().unwrap().metrics.admission(success);
    }

    fn store(&self, player: Option<Uuid>, record: Record) {
        let mut state = self.0.lock().unwrap();
        state.metrics.observe(&record);
        let record = Arc::new(record);
        if state.traces.len() == RECENT_TRACES {
            state.traces.pop_front();
        }
        state.traces.push_back(record.clone());
        let Some(player) = player else { return };
        if state.history.len() >= MAX_PLAYERS
            && !state.history.contains_key(&player)
            && let Some(old) = state
                .history
                .iter()
                .min_by_key(|(_, entries)| entries.back().map(|r| r.time_ms))
                .map(|(id, _)| *id)
        {
            state.history.remove(&old);
        }
        let entries = state.history.entry(player).or_default();
        if entries.len() == PER_PLAYER {
            entries.pop_front();
        }
        entries.push_back(record);
    }
}
