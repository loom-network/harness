use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Timer {
    pub id: String,
    pub delay_ms: Option<u64>,
    pub repeat_ms: Option<u64>,
    pub data: Option<Value>,
}

impl Timer {
    pub fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 64
            && self.delay_ms.is_none_or(|ms| (50..=86400000).contains(&ms))
            && self
                .repeat_ms
                .is_none_or(|ms| (100..=86400000).contains(&ms))
            && (self.delay_ms.is_some() || self.repeat_ms.is_none())
            && self
                .data
                .as_ref()
                .is_none_or(|value| value.to_string().len() <= 4096)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub id: Uuid,
    pub service: String,
    pub version: u16,
    pub method: String,
    pub data: Value,
}

impl Call {
    pub fn valid(&self) -> bool {
        !self.method.is_empty()
            && self.method.len() <= 64
            && self.service.len() <= 64
            && self.version > 0
            && self.data.to_string().len() <= 8192
    }
}
