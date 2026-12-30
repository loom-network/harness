mod denials;
mod history;
mod permissions;
use crate::operations::metrics::Metrics;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_PLAYERS: usize = 512;
const PER_PLAYER: usize = 32;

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
    pub source: String,
    pub requested: String,
    pub destination: String,
    pub reason: String,
    pub success: bool,
    pub elapsed_ms: f64,
    pub stages: Vec<Stage>,
}

#[derive(Default)]
struct State {
    sessions: HashMap<Uuid, SessionInfo>,
    history: HashMap<Uuid, VecDeque<Record>>,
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
                source: source.into(),
                requested: String::new(),
                destination: String::new(),
                reason: String::new(),
                success: false,
                elapsed_ms: 0.0,
                stages: Vec::new(),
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

    pub fn history(&self, player: Uuid) -> Vec<Record> {
        self.0
            .lock()
            .unwrap()
            .history
            .get(&player)
            .into_iter()
            .flatten()
            .rev()
            .cloned()
            .collect()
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

impl Trace {
    pub fn player(&mut self, player: Uuid) {
        self.player = Some(player);
    }

    pub fn route(&mut self, requested: &str) {
        self.record.as_mut().unwrap().requested = requested.chars().take(64).collect();
        self.stage("routing");
    }

    pub fn destination(&mut self, name: &str, reason: &str) {
        let record = self.record.as_mut().unwrap();
        record.destination = name.into();
        record.reason = reason.into();
    }

    pub fn stage(&mut self, name: &'static str) {
        let now = Instant::now();
        let stages = &mut self.record.as_mut().unwrap().stages;
        if stages.len() < 64 {
            stages.push(Stage {
                name: self.name,
                ms: now.duration_since(self.stage).as_secs_f64() * 1000.0,
            });
        }
        self.stage = now;
        self.name = name;
    }

    pub fn finish(&mut self, success: bool, reason: &str) {
        if self.record.is_none() {
            return;
        }
        self.stage("complete");
        let mut record = self.record.take().unwrap();
        record.success = success;
        if !success {
            record.reason = reason.chars().take(160).collect();
        }
        record.elapsed_ms = self.started.elapsed().as_secs_f64() * 1000.0;
        self.owner.store(self.player, record);
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.finish(false, "Interrupted");
    }
}
