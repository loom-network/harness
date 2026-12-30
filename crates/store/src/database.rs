use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub value: Value,
    pub expires: Option<u64>,
}

impl Record {
    pub fn permanent(value: Value) -> Self {
        Self {
            value,
            expires: None,
        }
    }

    pub fn active(&self, now: u64) -> bool {
        self.expires.is_none_or(|end| end > now)
    }
}

pub type Records = BTreeMap<String, Record>;
pub type Changes = BTreeMap<String, Option<Record>>;

#[derive(Default, Debug)]
pub struct Snapshot {
    pub revision: i64,
    pub records: Records,
}

#[derive(Clone, Copy)]
pub enum Selection<'a> {
    All,
    Legacy,
    Key(&'a str),
    Keys(&'a [String]),
    Prefix(&'a str),
}

impl Selection<'_> {
    pub fn includes(&self, key: &str) -> bool {
        match self {
            Self::All => true,
            Self::Legacy => {
                key == "@state"
                    || key.starts_with("player/")
                    || key.starts_with("network/")
                    || key.starts_with("server/")
            }
            Self::Key(id) => key == *id,
            Self::Keys(ids) => ids.iter().any(|id| id == key),
            Self::Prefix(prefix) => key.starts_with(prefix),
        }
    }
}

/// Each provider must publish the entire batch or reject a stale revision.
#[async_trait]
pub trait Database: Send + Sync {
    async fn namespaces(&self, prefix: &str) -> Result<Vec<String>>;
    async fn read(&self, namespace: &str, selection: Selection<'_>) -> Result<Snapshot>;
    async fn commit(&self, namespace: &str, revision: i64, changes: &Changes) -> Result<()>;
}
