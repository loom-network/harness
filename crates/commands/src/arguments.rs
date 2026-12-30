use crate::Context;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Argument {
    Bool,
    Integer { min: Option<i32>, max: Option<i32> },
    Long { min: Option<i64>, max: Option<i64> },
    Float { min: Option<f32>, max: Option<f32> },
    Double { min: Option<f64>, max: Option<f64> },
    Word,
    String,
    Greedy,
    Player,
    Players,
    Uuid,
    Server,
    Mode,
    Choice { values: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Integer(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    Player(Uuid),
    Players(Vec<Uuid>),
}

macro_rules! numeric {
    ($s:expr,$min:expr,$max:expr,$ty:ty,$variant:ident) => {{
        let n = $s.parse::<$ty>().map_err(|_| "Expected a number")?;
        if !n.is_finite() || $min.is_some_and(|v| n < v) || $max.is_some_and(|v| n > v) {
            return Err("Number outside allowed range");
        }
        Value::$variant(n)
    }};
}

impl Argument {
    pub(crate) fn validate(&self) -> Result<()> {
        match self {
            Self::Integer { min, max } => ensure!(
                min.zip(*max).is_none_or(|(a, b)| a <= b),
                "Invalid integer range"
            ),
            Self::Long { min, max } => ensure!(
                min.zip(*max).is_none_or(|(a, b)| a <= b),
                "Invalid long range"
            ),
            Self::Float { min, max } => ensure!(
                min.zip(*max).is_none_or(|(a, b)| a <= b)
                    && min.is_none_or(f32::is_finite)
                    && max.is_none_or(f32::is_finite),
                "Invalid float range"
            ),
            Self::Double { min, max } => ensure!(
                min.zip(*max).is_none_or(|(a, b)| a <= b)
                    && min.is_none_or(f64::is_finite)
                    && max.is_none_or(f64::is_finite),
                "Invalid double range"
            ),
            Self::Choice { values } => ensure!(
                !values.is_empty()
                    && values.len() <= 256
                    && values.iter().all(|v| !v.is_empty() && v.len() <= 128),
                "Invalid choices"
            ),
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn parse(&self, text: &str, context: &Context) -> Result<Value, &'static str> {
        fn player(text: &str, context: &Context) -> Result<Uuid, &'static str> {
            if text == "@s" {
                return context.self_id.ok_or("Player required");
            }
            context
                .players
                .iter()
                .find(|(name, id)| name.eq_ignore_ascii_case(text) || id.to_string() == text)
                .map(|(_, id)| *id)
                .ok_or("Player unavailable")
        }
        Ok(match self {
            Self::Bool => Value::Bool(text.parse().map_err(|_| "Expected true or false")?),
            Self::Integer { min, max } => {
                let n = text.parse::<i32>().map_err(|_| "Expected integer")?;
                if min.is_some_and(|v| n < v) || max.is_some_and(|v| n > v) {
                    return Err("Integer outside allowed range");
                }
                Value::Integer(n)
            }
            Self::Long { min, max } => {
                let n = text.parse::<i64>().map_err(|_| "Expected long")?;
                if min.is_some_and(|v| n < v) || max.is_some_and(|v| n > v) {
                    return Err("Long outside allowed range");
                }
                Value::Long(n)
            }
            Self::Float { min, max } => numeric!(text, min, max, f32, Float),
            Self::Double { min, max } => numeric!(text, min, max, f64, Double),
            Self::Uuid => Value::Player(text.parse().map_err(|_| "Invalid UUID")?),
            Self::Player => Value::Player(player(text, context)?),
            Self::Players => Value::Players(if text == "@a" {
                context.players.values().copied().collect()
            } else {
                text.split(',')
                    .map(|name| player(name, context))
                    .collect::<Result<_, _>>()?
            }),
            Self::Server if !context.servers.contains(text) => return Err("Server unavailable"),
            Self::Mode if !context.modes.contains(text) => return Err("Unknown mode"),
            Self::Choice { values } if !values.iter().any(|v| v == text) => {
                return Err("Unexpected option");
            }
            _ => Value::String(text.into()),
        })
    }
}
