use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Network,
    Server,
    Player,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mutation {
    Set {
        scope: Scope,
        key: String,
        value: Value,
        ttl: Option<u64>,
    },
    Delete {
        scope: Scope,
        key: String,
    },
    Increment {
        scope: Scope,
        key: String,
        delta: i64,
        min: Option<i64>,
        max: Option<i64>,
    },
    Check {
        scope: Scope,
        key: String,
        expected: Value,
    },
}

impl Mutation {
    pub fn key(&self, event: &super::Input) -> Option<String> {
        let (scope, key) = match self {
            Self::Set { scope, key, .. }
            | Self::Delete { scope, key }
            | Self::Increment { scope, key, .. }
            | Self::Check { scope, key, .. } => (scope, key),
        };
        if key.is_empty()
            || key.len() > 96
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return None;
        }
        Some(match scope {
            Scope::Network => format!("network/{key}"),
            Scope::Player => format!("player/{}/{key}", event.player),
            Scope::Server => format!("server/{}/{key}", event.server),
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Entry {
    pub value: Value,
    pub expires: Option<u64>,
}
