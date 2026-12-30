use crate::{Changes, Config, Database, Provider, Record, Selection, Snapshot};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use sqlx::{AnyPool, Row, any::AnyPoolOptions};
use std::time::Duration;

pub struct Sql {
    pool: AnyPool,
    postgres: bool,
    mysql: bool,
}

impl Sql {
    pub async fn connect(config: &Config) -> Result<Self> {
        sqlx::any::install_default_drivers();
        let postgres = matches!(
            config.provider,
            Provider::Postgres | Provider::PostgreSql | Provider::Cockroachdb
        );
        let mysql = matches!(
            config.provider,
            Provider::Mysql | Provider::Mariadb | Provider::Tidb
        );
        let url = if config.provider == Provider::Sqlite {
            let path = std::path::absolute(config.file())?;
            std::fs::create_dir_all(path.parent().context("Missing SQLite directory")?)?;
            let url = url::Url::from_file_path(path)
                .map_err(|_| anyhow::anyhow!("Invalid SQLite path"))?;
            let file = url.path();
            let file = if cfg!(windows) {
                file.trim_start_matches('/')
            } else {
                file
            };
            format!("sqlite:{file}?mode=rwc")
        } else {
            let url = config.url()?;
            ensure!(
                if mysql {
                    url.starts_with("mysql://")
                } else {
                    url.starts_with("postgres://") || url.starts_with("postgresql://")
                },
                "Unexpected SQL connection scheme"
            );
            url
        };
        let pool = AnyPoolOptions::new()
            .max_connections(config.pool_size)
            .acquire_timeout(Duration::from_secs(3))
            .connect(&url)
            .await
            .map_err(|error| {
                if config.provider == Provider::Sqlite {
                    anyhow::anyhow!("Cannot open SQLite store: {error}")
                } else {
                    anyhow::anyhow!("Cannot connect to SQL store")
                }
            })?;
        let result = Self {
            pool,
            postgres,
            mysql,
        };
        result.create().await?;
        Ok(result)
    }

    async fn create(&self) -> Result<()> {
        let (name, key, payload) = if self.mysql {
            (
                "VARCHAR(130) CHARACTER SET ascii COLLATE ascii_bin",
                "VARCHAR(256) CHARACTER SET ascii COLLATE ascii_bin",
                "MEDIUMTEXT",
            )
        } else {
            ("VARCHAR(130)", "VARCHAR(256)", "TEXT")
        };
        let table = format!(
            "CREATE TABLE IF NOT EXISTS harness_revisions (namespace {name} PRIMARY KEY, revision BIGINT NOT NULL)"
        );
        sqlx::query(&table).execute(&self.pool).await?;
        let table = format!(
            "CREATE TABLE IF NOT EXISTS harness_records (namespace {name} NOT NULL, record_key {key} NOT NULL, payload {payload} NOT NULL, PRIMARY KEY(namespace, record_key))"
        );
        sqlx::query(&table).execute(&self.pool).await?;
        Ok(())
    }

    fn query(&self, sql: &str) -> String {
        if self.postgres {
            return sql.to_owned();
        }
        sql.replace("$1", "?").replace("$2", "?").replace("$3", "?")
    }

    async fn revision(&self, namespace: &str) -> Result<i64> {
        let sql = self.query("SELECT revision FROM harness_revisions WHERE namespace = $1");
        let row = sqlx::query(&sql)
            .bind(namespace)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row
            .map(|r| r.try_get::<i64, _>(0))
            .transpose()?
            .unwrap_or(0))
    }
}

#[async_trait]
impl Database for Sql {
    async fn namespaces(&self, prefix: &str) -> Result<Vec<String>> {
        let rows = sqlx::query("SELECT namespace FROM harness_revisions")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|r| r.try_get::<String, _>(0))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|key| key.starts_with(prefix))
            .collect())
    }

    async fn read(&self, namespace: &str, selection: Selection<'_>) -> Result<Snapshot> {
        let revision = self.revision(namespace).await?;
        let parameters;
        let condition = match selection {
            Selection::All => "",
            Selection::Legacy => {
                " AND (record_key = '@state' OR record_key LIKE 'player/%' OR record_key LIKE 'network/%' OR record_key LIKE 'server/%')"
            }
            Selection::Key(_) => " AND record_key = $2",
            Selection::Keys(keys) => {
                let marks = (0..keys.len())
                    .map(|i| {
                        if self.postgres {
                            format!("${}", i + 2)
                        } else {
                            "?".into()
                        }
                    })
                    .collect::<Vec<_>>();
                parameters = format!(" AND record_key IN ({})", marks.join(","));
                &parameters
            }
            Selection::Prefix(_) => " AND record_key >= $2 AND record_key < $3",
        };
        let sql = self.query(&format!(
            "SELECT record_key, payload FROM harness_records WHERE namespace = $1{condition}"
        ));
        let mut query = sqlx::query(&sql).bind(namespace);
        match selection {
            Selection::Key(key) => query = query.bind(key),
            Selection::Keys(keys) => {
                for key in keys {
                    query = query.bind(key);
                }
            }
            Selection::Prefix(prefix) => query = query.bind(prefix).bind(format!("{prefix}~")),
            _ => {}
        }
        let mut snapshot = Snapshot {
            revision,
            ..Snapshot::default()
        };
        for row in query.fetch_all(&self.pool).await? {
            let key: String = row.try_get(0)?;
            if selection.includes(&key) {
                let value: String = row.try_get(1)?;
                snapshot
                    .records
                    .insert(key, serde_json::from_str::<Record>(&value)?);
            }
        }
        ensure!(
            self.revision(namespace).await? == revision,
            "Store changed during read"
        );
        Ok(snapshot)
    }

    async fn commit(&self, namespace: &str, revision: i64, changes: &Changes) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        if revision == 0 {
            let sql =
                self.query("INSERT INTO harness_revisions (namespace, revision) VALUES ($1, 0)");
            sqlx::query(&sql).bind(namespace).execute(&mut *tx).await?;
        }
        let update = self.query("UPDATE harness_revisions SET revision = revision + 1 WHERE namespace = $1 AND revision = $2");
        let rows = sqlx::query(&update)
            .bind(namespace)
            .bind(revision)
            .execute(&mut *tx)
            .await?;
        ensure!(rows.rows_affected() == 1, "Concurrent store write");
        let delete =
            self.query("DELETE FROM harness_records WHERE namespace = $1 AND record_key = $2");
        let upsert = self.query(if self.mysql {
            "INSERT INTO harness_records (namespace,record_key,payload) VALUES ($1,$2,$3) ON DUPLICATE KEY UPDATE payload=VALUES(payload)"
        } else {
            "INSERT INTO harness_records (namespace,record_key,payload) VALUES ($1,$2,$3) ON CONFLICT(namespace,record_key) DO UPDATE SET payload=excluded.payload"
        });
        for (key, value) in changes {
            if let Some(value) = value {
                sqlx::query(&upsert)
                    .bind(namespace)
                    .bind(key)
                    .bind(serde_json::to_string(value)?)
                    .execute(&mut *tx)
                    .await?;
            } else {
                sqlx::query(&delete)
                    .bind(namespace)
                    .bind(key)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}
