use crate::state::{Change, Snapshot};
use crate::{Reply, Request};
use anyhow::{Context, Result, ensure};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use std::net::IpAddr;
use std::time::Duration;

#[derive(Clone)]
pub struct PostgresAuthority {
    pool: PgPool,
    namespace: String,
}

#[derive(Debug)]
pub struct StorageUnavailable;

impl std::fmt::Display for StorageUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Coordinator database is unavailable")
    }
}

impl std::error::Error for StorageUnavailable {}

pub fn valid_namespace(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

impl PostgresAuthority {
    pub async fn connect(url: &str, namespace: &str) -> Result<Self> {
        ensure!(
            valid_namespace(namespace),
            "Invalid PostgreSQL coordination namespace"
        );
        let options: PgConnectOptions = url
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid PostgreSQL coordination URL"))?;
        let host = options.get_host();
        ensure!(
            host.parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback())
                || matches!(options.get_ssl_mode(), PgSslMode::VerifyFull),
            "PostgreSQL coordination requires sslmode=verify-full for non-loopback addresses"
        );
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(Duration::from_millis(900))
            .after_connect(|connection, _| {
                Box::pin(async move {
                    sqlx::query("SET statement_timeout = '1500ms'")
                        .execute(connection)
                        .await?;
                    Ok(())
                })
            })
            .connect_with(options)
            .await
            .context("Connecting to the PostgreSQL coordinator database")?;
        let authority = Self {
            pool,
            namespace: namespace.into(),
        };
        authority.initialize().await?;
        Ok(authority)
    }

    async fn initialize(&self) -> Result<()> {
        let mut transaction = self.pool.begin().await?;
        // Two new coordinators may initialize the table at the same time.
        sqlx::query("SELECT pg_advisory_xact_lock(1213157966, 1)")
            .execute(&mut *transaction)
            .await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS harness_coordination_v1 (namespace text PRIMARY KEY, snapshot text NOT NULL)")
            .execute(&mut *transaction)
            .await?;
        sqlx::query("INSERT INTO harness_coordination_v1 (namespace, snapshot) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(&self.namespace)
            .bind(serde_json::to_string(&Snapshot::default())?)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn execute(&self, request: Request) -> Result<Reply> {
        if matches!(request, Request::Probe) {
            sqlx::query_scalar::<_, i32>("SELECT 1 FROM harness_coordination_v1 WHERE namespace = $1 AND NOT pg_is_in_recovery() AND current_setting('transaction_read_only') = 'off'")
                .bind(&self.namespace)
                .fetch_one(&self.pool)
                .await.map_err(|_| StorageUnavailable)?;
            return Ok(Reply::default());
        }
        let mut transaction = self.pool.begin().await.map_err(|_| StorageUnavailable)?;
        sqlx::query("SET LOCAL lock_timeout = '900ms'")
            .execute(&mut *transaction)
            .await
            .map_err(|_| StorageUnavailable)?;
        let data: String = sqlx::query_scalar(
            "SELECT snapshot FROM harness_coordination_v1 WHERE namespace = $1 FOR UPDATE",
        )
        .bind(&self.namespace)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|_| StorageUnavailable)?;
        // Measure the lease time after acquiring the lock, using the same clock on every host.
        let now: i64 =
            sqlx::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
                .fetch_one(&mut *transaction)
                .await
                .map_err(|_| StorageUnavailable)?;
        let mut snapshot: Snapshot = serde_json::from_str(&data).map_err(|_| StorageUnavailable)?;
        let (reply, change) = snapshot.apply(request, u64::try_from(now)?)?;
        if !matches!(change, Change::None) {
            sqlx::query("UPDATE harness_coordination_v1 SET snapshot = $2 WHERE namespace = $1")
                .bind(&self.namespace)
                .bind(serde_json::to_string(&snapshot)?)
                .execute(&mut *transaction)
                .await
                .map_err(|_| StorageUnavailable)?;
        }
        transaction.commit().await.map_err(|_| StorageUnavailable)?;
        Ok(reply)
    }
}
