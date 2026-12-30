//! Language-neutral UI requests and interaction snapshots.
pub mod display;
pub mod form;
pub mod image;
mod item;
pub mod lang;
mod menu;
pub mod mini;
pub mod team;
mod text;

pub use item::{Item, Profile};
pub use menu::{Button, Click, Interaction, Menu};
pub use text::{Action, Component, Text};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Team {
        team: team::Team,
    },
    RemoveTeam {
        id: String,
    },
    ScreenEffect {
        name: String,
        duration: u16,
        #[serde(default)]
        amplifier: u8,
    },
    Display {
        display: Box<display::Display>,
    },
    HideDisplay {
        id: String,
    },
    Sidebar {
        title: Text,
        lines: Vec<Text>,
    },
    ClearSidebar,
    Map {
        image: image::MapImage,
    },
    Pack {
        pack: image::Pack,
    },
    RemovePack {
        id: Uuid,
    },
    Form {
        form: form::Form,
    },
    CancelForm,
    Menu {
        menu: Box<Menu>,
    },
    Close,
    Chat {
        text: Text,
    },
    ActionBar {
        text: Text,
    },
    Title {
        title: Text,
        #[serde(default)]
        subtitle: Text,
        #[serde(default = "fade")]
        fade_in: u16,
        #[serde(default = "stay")]
        stay: u16,
        #[serde(default = "fade")]
        fade_out: u16,
    },
    ClearTitle,
    Tab {
        header: Text,
        footer: Text,
    },
    BossBar {
        id: Uuid,
        title: Text,
        progress: f32,
        #[serde(default)]
        color: u8,
        #[serde(default)]
        divisions: u8,
    },
    RemoveBossBar {
        id: Uuid,
    },
    Sound {
        name: String,
        #[serde(default)]
        position: Option<[f64; 3]>,
        #[serde(default = "unit")]
        volume: f32,
        #[serde(default = "unit")]
        pitch: f32,
    },
    StopSound {
        name: String,
    },
    Particle {
        name: String,
        position: [f64; 3],
        #[serde(default)]
        spread: [f32; 3],
        #[serde(default)]
        speed: f32,
        count: u16,
    },
}

fn fade() -> u16 {
    10
}
fn stay() -> u16 {
    60
}
fn unit() -> f32 {
    1.0
}
