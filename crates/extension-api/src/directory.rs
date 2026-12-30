use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// A read-only, per-viewer snapshot of routing and presence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Directory {
    pub revision: u64,
    pub lobby: String,
    pub locale: Option<String>,
    pub previous_server: Option<String>,
    pub settings: Option<Settings>,
    pub players: Vec<PlayerInfo>,
    pub servers: Vec<ServerInfo>,
    pub groups: BTreeMap<String, Vec<String>>,
    pub modes: BTreeMap<String, String>,
    pub aliases: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub id: Uuid,
    pub name: String,
    pub server: String,
    pub session: Uuid,
    pub locale: Option<String>,
    pub previous_server: Option<String>,
    pub skin: Option<harness_ui::Profile>,
    pub region: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub view_distance: i8,
    pub chat_mode: u8,
    pub chat_colors: bool,
    pub skin_parts: u8,
    pub main_hand: u8,
    pub text_filtering: bool,
    pub server_listing: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServerInfo {
    pub id: String,
    pub tags: Vec<String>,
    pub protocol: u32,
    pub ready: bool,
    pub draining: bool,
    pub eligible: bool,
    pub players: u32,
    pub capacity: u32,
    pub reserved: u32,
    pub tps: f64,
    pub mspt: f64,
    pub p95: f64,
    pub queue: u32,
    pub overloaded_regions: u32,
    pub spawns: Vec<String>,
}
