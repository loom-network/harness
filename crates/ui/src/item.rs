use crate::Text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub name: Option<String>,
    pub uuid: Option<Uuid>,
    pub texture: Option<String>,
    pub signature: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub material: String,
    #[serde(default = "one")]
    pub count: u8,
    #[serde(default)]
    pub name: Option<Text>,
    #[serde(default)]
    pub lore: Vec<Text>,
    #[serde(default)]
    pub enchantments: BTreeMap<String, u8>,
    #[serde(default)]
    pub damage: Option<u32>,
    #[serde(default)]
    pub glint: Option<bool>,
    #[serde(default)]
    pub model: Option<u32>,
    #[serde(default)]
    pub unbreakable: bool,
    #[serde(default)]
    pub hide_tooltip: bool,
    #[serde(default)]
    pub hide_additional_tooltip: bool,
    #[serde(default)]
    pub head: Option<Profile>,
    #[serde(default)]
    pub data: BTreeMap<String, String>,
    #[serde(default)]
    pub map_id: Option<u32>,
}

fn one() -> u8 {
    1
}

impl Item {
    pub fn named(material: &str, name: String) -> Self {
        Self {
            material: material.into(),
            count: 1,
            name: Some(Text::Plain(name)),
            lore: Vec::new(),
            enchantments: BTreeMap::new(),
            damage: None,
            glint: None,
            model: None,
            unbreakable: false,
            hide_tooltip: false,
            hide_additional_tooltip: false,
            head: None,
            data: BTreeMap::new(),
            map_id: None,
        }
    }
}
