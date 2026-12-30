use crate::{Changes, Config, Database, Selection, Snapshot};
use anyhow::{Result, ensure};
use async_trait::async_trait;
use redis::{AsyncCommands, aio::MultiplexedConnection};
use std::collections::BTreeMap;

pub struct Redis {
    connection: MultiplexedConnection,
}

const COMMIT: &str = r#"
local revision = redis.call('HGET', KEYS[1], '@revision') or '0'
if revision ~= ARGV[1] then return 0 end
for i = 2, #ARGV, 2 do
  if ARGV[i + 1] == '' then
    redis.call('HDEL', KEYS[1], ARGV[i])
  else
    redis.call('HSET', KEYS[1], ARGV[i], ARGV[i + 1])
  end
end
return redis.call('HINCRBY', KEYS[1], '@revision', 1)
"#;

impl Redis {
    pub async fn connect(config: &Config) -> Result<Self> {
        let client = redis::Client::open(config.url()?)
            .map_err(|_| anyhow::anyhow!("Invalid Redis connection"))?;
        let connection = client
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| anyhow::anyhow!("Cannot connect to Redis"))?;
        Ok(Self { connection })
    }
}

#[async_trait]
impl Database for Redis {
    async fn namespaces(&self, prefix: &str) -> Result<Vec<String>> {
        let mut conn = self.connection.clone();
        let mut scan = conn.scan_match::<_, String>(format!("{prefix}*")).await?;
        let mut names = Vec::new();
        while let Some(name) = scan.next_item().await {
            names.push(name);
        }
        names.sort();
        names.dedup();
        Ok(names)
    }

    async fn read(&self, namespace: &str, selection: Selection<'_>) -> Result<Snapshot> {
        let mut conn = self.connection.clone();
        let mut data: BTreeMap<String, String> = match selection {
            Selection::Keys(keys) => {
                let fields = std::iter::once("@revision")
                    .chain(keys.iter().map(String::as_str))
                    .collect::<Vec<_>>();
                let values: Vec<Option<String>> = conn.hget(namespace, &fields).await?;
                fields
                    .into_iter()
                    .zip(values)
                    .filter_map(|(key, value)| value.map(|v| (key.into(), v)))
                    .collect()
            }
            Selection::Key(key) => {
                let values: Vec<Option<String>> = conn.hget(namespace, &["@revision", key]).await?;
                ["@revision", key]
                    .into_iter()
                    .zip(values)
                    .filter_map(|(key, value)| value.map(|v| (key.into(), v)))
                    .collect()
            }
            _ => conn.hgetall(namespace).await?,
        };
        let mut snapshot = Snapshot::default();
        if let Some(revision) = data.remove("@revision") {
            snapshot.revision = revision.parse()?;
        }
        for (key, value) in data {
            if selection.includes(&key) {
                snapshot.records.insert(key, serde_json::from_str(&value)?);
            }
        }
        Ok(snapshot)
    }

    async fn commit(&self, namespace: &str, revision: i64, changes: &Changes) -> Result<()> {
        let mut conn = self.connection.clone();
        let mut command = redis::cmd("EVAL");
        command.arg(COMMIT).arg(1).arg(namespace).arg(revision);
        for (key, value) in changes {
            command.arg(key);
            command.arg(
                value
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()?
                    .unwrap_or_default(),
            );
        }
        let result: i64 = command.query_async(&mut conn).await?;
        ensure!(result == revision + 1, "Concurrent store write");
        Ok(())
    }
}
