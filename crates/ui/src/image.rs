use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapImage {
    pub id: u32,
    pub asset: Option<String>,
    pub endpoint: Option<String>,
    #[serde(default)]
    pub avatar: bool,
    pub qr: Option<String>,
    pub crop: Option<[u32; 4]>,
    pub grid: Option<[u32; 2]>,
    pub overlay: Option<Overlay>,
    pub label: Option<Label>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {
    pub asset: String,
    pub position: [i32; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    pub font: String,
    pub value: String,
    pub position: [i32; 2],
    pub size: f32,
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub id: Uuid,
    pub url: String,
    pub sha1: String,
    #[serde(default)]
    pub required: bool,
    pub prompt: Option<crate::Text>,
}
