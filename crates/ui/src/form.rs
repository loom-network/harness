use crate::Text;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub id: String,
    pub title: Text,
    pub fields: Vec<Field>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: u32,
    #[serde(default)]
    pub return_to_menu: bool,
    #[serde(default)]
    pub resume_on_switch: bool,
}

fn default_timeout() -> u32 {
    60000
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub label: Text,
    pub input: Input,
    #[serde(default)]
    pub when: Option<Condition>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Condition {
    pub field: String,
    pub equals: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Input {
    Text {
        #[serde(default)]
        min: usize,
        #[serde(default = "max_text")]
        max: usize,
    },
    Sign {
        #[serde(default)]
        min: usize,
        #[serde(default = "max_text")]
        max: usize,
    },
    Book {
        #[serde(default)]
        min: usize,
        #[serde(default = "max_book")]
        max: usize,
    },
    Anvil {
        #[serde(default)]
        min: usize,
        #[serde(default = "max_anvil")]
        max: usize,
    },
    Clickable {
        options: Vec<String>,
    },
    Toggle,
    Choice {
        options: Vec<String>,
    },
    Dropdown {
        options: Vec<String>,
    },
    Slider {
        min: f64,
        max: f64,
        #[serde(default = "step")]
        step: f64,
    },
    Number {
        min: f64,
        max: f64,
    },
}

fn step() -> f64 {
    1.0
}
fn max_book() -> usize {
    4096
}
fn max_anvil() -> usize {
    50
}
fn max_text() -> usize {
    256
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
}

pub type Values = BTreeMap<String, Value>;

impl Form {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_empty() && self.id.len() <= 64,
            "Invalid form ID"
        );
        ensure!(
            (1..=32).contains(&self.fields.len()),
            "Expected 1 to 32 input fields"
        );
        ensure!(
            (1000..=300000).contains(&self.timeout_ms),
            "Invalid form timeout"
        );
        let mut names = BTreeSet::new();
        for field in &self.fields {
            ensure!(
                !field.name.is_empty() && field.name.len() <= 64,
                "Invalid field name"
            );
            if let Some(condition) = &field.when {
                ensure!(
                    names.contains(&condition.field),
                    "Condition must reference an earlier field"
                );
            }
            ensure!(names.insert(&field.name), "Duplicate field");
            match &field.input {
                Input::Book { min, max } => {
                    ensure!(min <= max && *max <= 4096, "Invalid book limits")
                }
                Input::Text { min, max } | Input::Sign { min, max } => {
                    ensure!(min <= max && *max <= 256, "Invalid text limits")
                }
                Input::Anvil { min, max } => {
                    ensure!(min <= max && *max <= 50, "Invalid anvil limits")
                }
                Input::Choice { options }
                | Input::Dropdown { options }
                | Input::Clickable { options } => {
                    ensure!(
                        (1..=32).contains(&options.len())
                            && options
                                .iter()
                                .all(|v| !v.trim().is_empty() && v.len() <= 96),
                        "Invalid choices"
                    );
                }
                Input::Number { min, max } | Input::Slider { min, max, .. } => {
                    ensure!(
                        min.is_finite() && max.is_finite() && min <= max,
                        "Invalid number limits"
                    );
                }
                Input::Toggle => {}
            }
            if let Input::Slider { step, .. } = &field.input {
                ensure!(step.is_finite() && *step > 0.0, "Invalid step");
            }
        }
        Ok(())
    }

    pub fn next(&self, values: &Values) -> Option<&Field> {
        self.fields.iter().find(|field| {
            !values.contains_key(&field.name)
                && field
                    .when
                    .as_ref()
                    .is_none_or(|when| values.get(&when.field) == Some(&when.equals))
        })
    }
}

impl Input {
    pub fn parse(&self, value: &str) -> Result<Value> {
        match self {
            Self::Text { min, max }
            | Self::Anvil { min, max }
            | Self::Sign { min, max }
            | Self::Book { min, max } => {
                ensure!(
                    (*min..=*max).contains(&value.chars().count()),
                    "Enter {min}–{max} characters"
                );
                Ok(Value::Text(value.into()))
            }
            Self::Toggle => match value.to_ascii_lowercase().as_str() {
                "yes" | "true" | "on" => Ok(Value::Bool(true)),
                "no" | "false" | "off" => Ok(Value::Bool(false)),
                _ => anyhow::bail!("Choose yes or no"),
            },
            Self::Choice { options } | Self::Dropdown { options } | Self::Clickable { options } => {
                let selected = options
                    .iter()
                    .find(|option| option.eq_ignore_ascii_case(value))
                    .or_else(|| {
                        value
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| i.checked_sub(1))
                            .and_then(|index| options.get(index))
                    });
                Ok(Value::Text(
                    selected
                        .ok_or_else(|| anyhow::anyhow!("Choose a listed option"))?
                        .clone(),
                ))
            }
            Self::Number { min, max } | Self::Slider { min, max, .. } => {
                let value = value
                    .parse::<f64>()
                    .map_err(|_| anyhow::anyhow!("Enter a number"))?;
                ensure!(
                    value.is_finite() && (*min..=*max).contains(&value),
                    "Enter a number from {min} to {max}"
                );
                if let Self::Slider { step, .. } = self {
                    let steps = (value - min) / step;
                    ensure!(
                        (steps - steps.round()).abs() < 1e-8,
                        "Use increments of {step}"
                    );
                }
                Ok(Value::Number(value))
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Submission {
    pub id: String,
    pub values: Values,
    pub reason: Option<String>,
}
