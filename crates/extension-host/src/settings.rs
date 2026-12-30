use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub(super) version: u16,
    pub(super) defaults: Map<String, Value>,
    #[serde(default)]
    migrations: BTreeMap<u16, BTreeMap<String, String>>,
    #[serde(default)]
    pub(super) env: BTreeMap<String, String>,
}

impl Schema {
    pub fn load(&self, path: &Path) -> Result<Value> {
        ensure!(
            self.version > 0 && self.defaults.len() <= 64,
            "Invalid config schema"
        );
        let (mut version, mut data) = if path.try_exists()? {
            ensure!(
                !path.is_symlink() && path.metadata()?.len() <= 32768,
                "Invalid config file"
            );
            let mut raw = serde_json::from_slice::<Map<String, Value>>(&std::fs::read(path)?)?;
            let version = raw
                .remove("version")
                .and_then(|v| v.as_u64())
                .context("Missing config version")?;
            (u16::try_from(version)?, raw)
        } else {
            (self.version, Map::new())
        };
        ensure!(
            version > 0 && version <= self.version,
            "Incompatible config version"
        );
        while version < self.version {
            let renames = self
                .migrations
                .get(&version)
                .context("Missing config migration")?;
            for (old, new) in renames {
                if let Some(value) = data.remove(old) {
                    ensure!(
                        data.insert(new.clone(), value).is_none(),
                        "Conflicting config migration"
                    );
                }
            }
            version += 1;
        }
        for (key, variable) in &self.env {
            ensure!(
                self.defaults.contains_key(key) && variable.starts_with("HARNESS_ADDON_"),
                "Invalid config variable"
            );
            if let Ok(value) = std::env::var(variable) {
                let value = if self.defaults[key].is_string() {
                    Value::String(value)
                } else {
                    serde_json::from_str(&value)?
                };
                data.insert(key.clone(), value);
            }
        }
        self.validate(data)
    }

    pub(super) fn validate(&self, data: Map<String, Value>) -> Result<Value> {
        let mut result = self.defaults.clone();
        for (key, value) in data {
            let default = result.get(&key).context("Unknown config key")?;
            ensure!(
                std::mem::discriminant(default) == std::mem::discriminant(&value)
                    && (!default.is_i64() || value.is_i64()),
                "Wrong config type for {key}"
            );
            result.insert(key, value);
        }
        let value = Value::Object(result);
        ensure!(value.to_string().len() <= 32768, "Config too large");
        Ok(value)
    }
}
