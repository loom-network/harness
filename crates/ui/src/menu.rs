use crate::{Item, Text};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    pub slot: u8,
    pub item: Item,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub cooldown_ms: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menu {
    pub id: String,
    pub title: Text,
    pub rows: u8,
    pub buttons: Vec<Button>,
    #[serde(default)]
    pub filler: Option<Item>,
    #[serde(default)]
    pub border: Option<Item>,
    #[serde(default)]
    pub back: Option<String>,
}

impl Menu {
    pub fn validate(&self) -> Result<()> {
        ensure!((1..=6).contains(&self.rows), "Expected 1 to 6 chest rows");
        ensure!(
            !self.id.is_empty() && self.id.len() <= 64,
            "Invalid menu ID"
        );
        ensure!(
            self.back.as_ref().is_none_or(|s| s.len() <= 128),
            "Invalid back action"
        );
        let mut seen = BTreeSet::new();
        for button in &self.buttons {
            ensure!(
                button.slot < self.rows * 9 && seen.insert(button.slot),
                "Invalid menu slot"
            );
            ensure!(
                button.action.len() <= 128 && button.cooldown_ms <= 60000,
                "Invalid action"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Click {
    Left,
    Right,
    ShiftLeft,
    ShiftRight,
    Hotbar,
    Middle,
    Drop,
    Drag,
    Double,
    Back,
    Close,
    Submit,
    Cancel,
}

impl Click {
    pub fn from_wire(mode: usize, button: u8) -> Option<Self> {
        Some(match (mode, button) {
            (0, 0) => Self::Left,
            (0, 1) => Self::Right,
            (1, 0) => Self::ShiftLeft,
            (1, 1) => Self::ShiftRight,
            (2, 0..=8 | 40) => Self::Hotbar,
            (3, 2) => Self::Middle,
            (4, 0..=1) => Self::Drop,
            (5, 0..=2 | 4..=6 | 8..=10) => Self::Drag,
            (6, 0) => Self::Double,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interaction {
    pub menu: String,
    pub action: String,
    pub click: Click,
    pub slot: Option<u8>,
    pub button: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission: Option<crate::form::Submission>,
}
