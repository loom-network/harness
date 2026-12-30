use crate::Text;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Team {
    pub id: String,
    pub players: Vec<String>,
    #[serde(default)]
    pub prefix: Text,
    #[serde(default)]
    pub suffix: Text,
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub hide_name: bool,
}
