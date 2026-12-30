use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Sqlite,
    Postgres,
    Mysql,
    Mongo,
    Redis,
    #[serde(rename = "postgresql")]
    PostgreSql,
    Cockroachdb,
    Mariadb,
    Tidb,
    Mongodb,
    Valkey,
    Sqlserver,
    Oracle,
    Db2,
    Odbc,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub provider: Provider,
    pub path: Option<PathBuf>,
    pub url_env: Option<String>,
    pub namespace: String,
    pub database: Option<String>,
    pub pool_size: u32,
    #[serde(skip)]
    pub base: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: Provider::Sqlite,
            path: None,
            url_env: None,
            namespace: "harness".into(),
            database: None,
            pool_size: 8,
            base: PathBuf::new(),
        }
    }
}

pub fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            identifier(&self.namespace) && (1..=64).contains(&self.pool_size),
            "Invalid store namespace or pool size"
        );
        if self.provider == Provider::Sqlite {
            ensure!(
                self.url_env.is_none() && self.database.is_none(),
                "SQLite uses a path"
            );
        } else {
            ensure!(self.path.is_none(), "Remote stores use url_env");
            let name = self.url_env.as_deref().context("Missing store url_env")?;
            ensure!(
                name.bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
                    && !name.is_empty(),
                "Invalid store environment variable"
            );
        }
        if let Some(name) = &self.database {
            ensure!(
                matches!(self.provider, Provider::Mongo | Provider::Mongodb) && identifier(name),
                "Invalid MongoDB database"
            );
        }
        Ok(())
    }

    pub fn file(&self) -> PathBuf {
        self.base.join(
            self.path
                .as_deref()
                .unwrap_or_else(|| Path::new("addons/data/harness.sqlite")),
        )
    }

    pub(crate) fn url(&self) -> Result<String> {
        let variable = self
            .url_env
            .as_ref()
            .context("Missing connection environment variable")?;
        std::env::var(variable)
            .with_context(|| format!("Missing store environment variable {variable}"))
    }
}
