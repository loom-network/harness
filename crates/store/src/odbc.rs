use crate::{Changes, Config, Database, Provider, Selection, Snapshot};
use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use odbc_api::{Connection, ConnectionOptions, Cursor, IntoParameter, environment};
use std::sync::{Arc, Mutex};

type Session = Connection<'static>;

pub struct Odbc {
    connection: Arc<Mutex<Session>>,
}

impl Odbc {
    pub async fn connect(config: &Config) -> Result<Self> {
        let provider = config.provider;
        let url = config.url()?;
        tokio::task::spawn_blocking(move || {
            let options = ConnectionOptions {
                login_timeout_sec: Some(5),
                ..Default::default()
            };
            let connection = environment()?
                .connect_with_connection_string(&url, options)
                .map_err(|_| anyhow::anyhow!("Cannot connect to ODBC store"))?;
            let (text, number, payload) = match provider {
                Provider::Sqlserver => ("VARCHAR", "BIGINT", "VARCHAR(MAX)"),
                Provider::Oracle => ("VARCHAR2", "NUMBER(19)", "CLOB"),
                Provider::Db2 => ("VARCHAR", "BIGINT", "CLOB(128K)"),
                _ => ("VARCHAR", "BIGINT", "TEXT"),
            };
            let revisions = format!(
                "CREATE TABLE harness_revisions (namespace {text}(130) PRIMARY KEY, revision {number} NOT NULL)"
            );
            let records = format!(
                "CREATE TABLE harness_records (namespace {text}(130) NOT NULL, record_key {text}(256) NOT NULL, payload {payload} NOT NULL, PRIMARY KEY(namespace,record_key))"
            );
            for (table, ddl) in [("harness_revisions", revisions), ("harness_records", records)] {
                let probe = format!("SELECT namespace FROM {table} WHERE 1=0");
                if connection.execute(&probe, (), Some(5)).is_err() {
                    connection.execute(&ddl, (), Some(5))?;
                }
            }
            connection.set_autocommit(false)?;
            Ok(Self { connection: Arc::new(Mutex::new(connection)) })
        }).await?
    }

    async fn run<T: Send + 'static>(
        &self,
        action: impl FnOnce(&Session) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            let connection = connection
                .lock()
                .map_err(|_| anyhow::anyhow!("ODBC session failed"))?;
            match action(&connection) {
                Ok(value) => {
                    connection.commit()?;
                    Ok(value)
                }
                Err(error) => {
                    connection.rollback()?;
                    Err(error)
                }
            }
        })
        .await?
    }
}

fn revision(conn: &Session, namespace: &str) -> Result<i64> {
    let mut rows = conn
        .execute(
            "SELECT revision FROM harness_revisions WHERE namespace = ?",
            &namespace.into_parameter(),
            Some(5),
        )?
        .context("Missing revision cursor")?;
    let Some(mut row) = rows.next_row()? else {
        return Ok(0);
    };
    let mut bytes = Vec::new();
    row.get_text(1, &mut bytes)?;
    Ok(std::str::from_utf8(&bytes)?.trim().parse()?)
}

fn read(conn: &Session, namespace: &str, selection: Selection<'_>) -> Result<Snapshot> {
    let mut result = Snapshot {
        revision: revision(conn, namespace)?,
        ..Default::default()
    };
    let sql = "SELECT record_key,payload FROM harness_records WHERE namespace = ?";
    let key = match selection {
        Selection::Key(key) => Some(key),
        _ => None,
    };
    let mut rows = if let Some(key) = key {
        conn.execute(
            &format!("{sql} AND record_key = ?"),
            (&namespace.into_parameter(), &key.into_parameter()),
            Some(5),
        )?
    } else {
        conn.execute(sql, &namespace.into_parameter(), Some(5))?
    }
    .context("Missing record cursor")?;
    while let Some(mut row) = rows.next_row()? {
        let mut bytes = Vec::new();
        row.get_text(1, &mut bytes)?;
        let key = String::from_utf8(bytes)?;
        if selection.includes(&key) {
            let mut payload = Vec::new();
            row.get_text(2, &mut payload)?;
            result
                .records
                .insert(key, serde_json::from_slice(&STANDARD.decode(payload)?)?);
        }
    }
    drop(rows);
    ensure!(
        result.revision == revision(conn, namespace)?,
        "Store changed during read"
    );
    Ok(result)
}

enum OwnedSelection {
    Key(String),
    Prefix(String),
    Keys(Vec<String>),
    Legacy,
    All,
}

impl From<Selection<'_>> for OwnedSelection {
    fn from(value: Selection<'_>) -> Self {
        match value {
            Selection::Key(key) => Self::Key(key.to_owned()),
            Selection::Prefix(prefix) => Self::Prefix(prefix.to_owned()),
            Selection::Keys(keys) => Self::Keys(keys.to_vec()),
            Selection::Legacy => Self::Legacy,
            Selection::All => Self::All,
        }
    }
}

#[async_trait]
impl Database for Odbc {
    async fn namespaces(&self, prefix: &str) -> Result<Vec<String>> {
        let prefix = prefix.to_owned();
        self.run(move |conn| {
            let mut rows = conn
                .execute("SELECT namespace FROM harness_revisions", (), Some(5))?
                .context("Missing namespace cursor")?;
            let mut names = Vec::new();
            while let Some(mut row) = rows.next_row()? {
                let mut bytes = Vec::new();
                row.get_text(1, &mut bytes)?;
                let name = String::from_utf8(bytes)?;
                if name.starts_with(&prefix) {
                    names.push(name);
                }
            }
            Ok(names)
        })
        .await
    }

    async fn read(&self, namespace: &str, selection: Selection<'_>) -> Result<Snapshot> {
        let namespace = namespace.to_owned();
        let selection = OwnedSelection::from(selection);
        self.run(move |conn| {
            let selection = match &selection {
                OwnedSelection::Key(key) => Selection::Key(key),
                OwnedSelection::Prefix(prefix) => Selection::Prefix(prefix),
                OwnedSelection::Keys(keys) => Selection::Keys(keys),
                OwnedSelection::Legacy => Selection::Legacy,
                OwnedSelection::All => Selection::All,
            };
            read(conn, &namespace, selection)
        })
        .await
    }

    async fn commit(&self, namespace: &str, revision: i64, changes: &Changes) -> Result<()> {
        let namespace = namespace.to_owned();
        let changes = changes.clone();
        self.run(move |conn| {
            let name = namespace.as_str().into_parameter();
            if revision == 0 {
                conn.execute(
                    "INSERT INTO harness_revisions (namespace,revision) VALUES (?,0)",
                    &name,
                    Some(5),
                )?;
            }
            let mut statement = conn.prepare(
                "UPDATE harness_revisions SET revision=revision+1 WHERE namespace=? AND revision=?",
            )?;
            statement.execute((&name, &revision))?;
            ensure!(statement.row_count()? == Some(1), "Concurrent store write");
            for (key, value) in changes {
                let key = key.as_str().into_parameter();
                conn.execute(
                    "DELETE FROM harness_records WHERE namespace=? AND record_key=?",
                    (&name, &key),
                    Some(5),
                )?;
                if let Some(value) = value {
                    let payload = STANDARD.encode(serde_json::to_vec(&value)?);
                    conn.execute(
                        "INSERT INTO harness_records (namespace,record_key,payload) VALUES (?,?,?)",
                        (&name, &key, &payload.as_str().into_parameter()),
                        Some(5),
                    )?;
                }
            }
            Ok(())
        })
        .await
    }
}
