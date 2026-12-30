//! Durable addon storage and provider-independent document operations.
mod config;
mod database;
mod locking;
mod migration;
mod mongo;
mod odbc;
mod redis;
mod sql;
pub use config::{Config, Provider, identifier};
pub use database::{Changes, Database, Record, Records, Selection, Snapshot};

use anyhow::{Result, ensure};
use std::{sync::Arc, time::Duration};
use tokio::sync::OnceCell;

#[derive(Clone)]
pub struct Store {
    config: Config,
    backend: Arc<OnceCell<Arc<dyn Database>>>,
}

impl Store {
    pub fn new(config: Config) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            config,
            backend: Default::default(),
        })
    }

    pub fn custom(config: Config, backend: Arc<dyn Database>) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            config,
            backend: Arc::new(OnceCell::new_with(Some(backend))),
        })
    }

    pub fn namespace_prefix(&self) -> String {
        format!("{}/", self.config.namespace)
    }

    pub fn namespace(&self, addon: &str) -> Result<String> {
        ensure!(identifier(addon), "Invalid storage owner");
        Ok(format!("{}/{}", self.config.namespace, addon))
    }

    async fn connect(&self) -> Result<Arc<dyn Database>> {
        let config = &self.config;
        Ok(match config.provider {
            Provider::Mongo | Provider::Mongodb => Arc::new(mongo::Mongo::connect(config).await?),
            Provider::Redis | Provider::Valkey => Arc::new(redis::Redis::connect(config).await?),
            Provider::Sqlserver | Provider::Oracle | Provider::Db2 | Provider::Odbc => {
                Arc::new(odbc::Odbc::connect(config).await?)
            }
            _ => Arc::new(sql::Sql::connect(config).await?),
        })
    }

    pub async fn database(&self) -> Result<&dyn Database> {
        let database = self
            .backend
            .get_or_try_init(|| async {
                tokio::time::timeout(Duration::from_secs(8), self.connect()).await?
            })
            .await?;
        Ok(database.as_ref())
    }

    pub async fn read(&self, addon: &str, selection: Selection<'_>) -> Result<Snapshot> {
        if let Selection::Keys(keys) = selection {
            ensure!(!keys.is_empty() && keys.len() <= 256, "Invalid key count");
        }
        self.database()
            .await?
            .read(&self.namespace(addon)?, selection)
            .await
    }

    pub async fn commit(&self, addon: &str, revision: i64, changes: &Changes) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        ensure!((0..i64::MAX).contains(&revision), "Invalid store revision");
        for (key, record) in changes {
            ensure!(
                key.len() <= 256
                    && key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_./@".contains(&c)),
                "Invalid record key"
            );
            if let Some(record) = record {
                ensure!(
                    serde_json::to_vec(record)?.len() <= 65536,
                    "Record exceeds 64 KiB"
                );
            }
        }
        self.database()
            .await?
            .commit(&self.namespace(addon)?, revision, changes)
            .await
    }
}
