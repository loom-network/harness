use crate::{Item, Text};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub id: String,
    pub position: [f64; 3],
    pub content: Content,
    #[serde(default = "unit")]
    pub scale: [f32; 3],
    #[serde(default)]
    pub billboard: u8,
    pub hitbox: Option<[f32; 2]>,
}

fn unit() -> [f32; 3] {
    [1.0; 3]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Content {
    Text { text: Text },
    Item { item: Box<Item> },
    Block { state: u32 },
    Npc { npc: Box<Npc> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Npc {
    pub name: String,
    pub skin: Option<String>,
    pub signature: Option<String>,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pose: u8,
    #[serde(default)]
    pub equipment: std::collections::BTreeMap<String, Item>,
}
