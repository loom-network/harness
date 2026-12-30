use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

/// An event-bound reader. It can only see the calling addon's records.
pub type Reader = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub collection: String,
    pub id: String,
    pub value: Option<Value>,
    pub ttl: Option<u64>,
    #[serde(default)]
    pub insert: bool,
    #[serde(default)]
    pub indexes: Vec<Index>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub field: String,
    pub unique: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Query {
    pub collection: String,
    pub id: Option<String>,
    pub ids: Option<Vec<String>>,
    pub filter: serde_json::Map<String, Value>,
    pub sort: Option<String>,
    pub descending: bool,
    pub limit: Option<usize>,
    pub offset: usize,
    pub count: bool,
    pub indexes: Vec<Index>,
}
