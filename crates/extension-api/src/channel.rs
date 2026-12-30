use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Publication {
    pub topic: String,
    pub data: Value,
    pub recipient: Option<String>,
}

impl Publication {
    pub fn valid(&self) -> bool {
        valid_topic(&self.topic) && self.data.to_string().len() <= 8192
    }
}

pub fn valid_topic(topic: &str) -> bool {
    !topic.is_empty()
        && topic.len() <= 64
        && topic
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c))
}
