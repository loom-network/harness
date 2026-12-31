mod hover;
mod layout;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

const FILE: &str = "server-list.toml";
const MAX_FILE: u64 = 16_384;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ServerList {
    motd: Vec<Line>,
    player_list: Vec<Line>,
    online: Option<u32>,
    max: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Line {
    left: String,
    center: String,
    right: String,
}

impl Line {
    fn columns(&self) -> [&str; 3] {
        [&self.left, &self.center, &self.right]
    }
}

pub(crate) struct Status<'a> {
    pub route: &'a str,
    pub version: &'a str,
    pub protocol: u32,
    pub online: u32,
    pub capacity: u32,
    pub ready: usize,
}

impl ServerList {
    pub(crate) fn load(base: &Path) -> Result<Self> {
        let file = base.join(FILE);
        let meta = match fs::symlink_metadata(&file) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error).context("Cannot read server-list settings"),
        };
        ensure!(
            meta.is_file() && meta.len() <= MAX_FILE,
            "Invalid server-list.toml file"
        );
        let listing: Self = toml::from_str(&fs::read_to_string(file)?)?;
        listing.validate()?;
        Ok(listing)
    }

    pub(crate) fn save(&self, base: &Path) -> Result<()> {
        let file = base.join(FILE);
        ensure!(!file.is_symlink(), "Invalid server-list.toml path");
        let data = toml::to_string_pretty(self)?;
        let temp = base.join(format!(".server-list-{}.tmp", Uuid::new_v4()));
        let result = (|| -> Result<()> {
            let mut staging = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            staging.write_all(data.as_bytes())?;
            staging.sync_all()?;
            drop(staging);
            fs::rename(&temp, file)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.context("Could not save server-list.toml")
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(self.motd.len() <= 2, "Use up to two MOTD lines.");
        ensure!(
            self.player_list.len() <= 12,
            "Use up to twelve hover lines."
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= 3_700,
            "The server list settings are too large."
        );
        for text in self
            .motd
            .iter()
            .chain(&self.player_list)
            .flat_map(Line::columns)
        {
            ensure!(
                text.len() <= 128 && !text.chars().any(char::is_control),
                "Each column must fit in 128 bytes and contain no line breaks."
            );
            layout::spans(text.to_owned())?;
        }
        ensure!(
            self.online
                .into_iter()
                .chain(self.max)
                .all(|n| n <= i32::MAX as u32),
            "Displayed counts must be between 0 and 2,147,483,647."
        );
        Ok(())
    }

    pub(crate) fn render(&self, status: Status<'_>) -> Result<Value> {
        let online = self.online.unwrap_or(status.online);
        let max = self.max.unwrap_or(status.capacity);
        let vars = [
            ("{online}", online.to_string()),
            ("{max}", max.to_string()),
            ("{total_players}", status.online.to_string()),
            ("{capacity}", status.capacity.to_string()),
            ("{ready_servers}", status.ready.to_string()),
            ("{route}", status.route.into()),
            ("{version}", status.version.into()),
        ];
        let expand = |text: &str| {
            let mut text = text.to_owned();
            for (key, value) in &vars {
                text = text.replace(key, value);
            }
            layout::spans(text)
        };
        let columns = |line: &Line| {
            let [left, center, right] = line.columns();
            Ok::<_, anyhow::Error>([expand(left)?, expand(center)?, expand(right)?])
        };
        let description = if self.motd.is_empty() {
            json!({"text":format!("Harness | {}", status.route)})
        } else {
            let width = if status.protocol >= 773 { 267 } else { 271 };
            let mut extra = Vec::new();
            for (index, line) in self.motd.iter().enumerate() {
                if index > 0 {
                    extra.push(json!({"text":"\n"}));
                }
                let spans = layout::compose(columns(line)?, width);
                extra.extend(spans.into_iter().map(layout::Span::json));
            }
            json!({"text":"", "extra":extra})
        };
        let mut players = json!({"online":online,"max":max});
        if !self.player_list.is_empty() {
            let lines: Vec<_> = self
                .player_list
                .iter()
                .map(columns)
                .collect::<Result<_>>()?;
            let width = lines
                .iter()
                .map(|line| {
                    let [left, center, right] = line.each_ref().map(|spans| layout::width(spans));
                    if center == 0 {
                        left + right + 4
                    } else {
                        center + 2 * left.max(right) + 8
                    }
                })
                .max()
                .unwrap_or(0)
                .clamp(120, 260);
            let sample: Vec<_> = lines.into_iter().enumerate().map(|(index, line)| {
                    json!({"id":Uuid::from_u128(index as u128 + 1), "name":hover::legacy(layout::compose(line, width), width)})
            }).collect();
            players["sample"] = json!(sample);
        }
        Ok(json!({"description":description,"players":players,
            "version":{"name":status.version,"protocol":status.protocol}, "enforcesSecureChat":false}))
    }
}
