mod failover;
pub(crate) mod gateway;
mod service;
mod storage_health;
use anyhow::{Context, Result, ensure};
use harness_coordination::{Identity, Reply, Request};
use serde::Deserialize;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub address: SocketAddr,
    pub state: Option<PathBuf>,
    pub postgres_namespace: Option<String>,
    pub id: Uuid,
    pub replacement: Option<SocketAddr>,
    pub gateway: Option<gateway::Config>,
}

impl Config {
    pub(crate) fn validate_storage(&self) -> Result<()> {
        ensure!(
            self.state.is_some() != self.postgres_namespace.is_some(),
            "Configure exactly one of cluster.state or cluster.postgres_namespace"
        );
        ensure!(
            self.postgres_namespace
                .as_deref()
                .is_none_or(harness_coordination::valid_namespace),
            "Invalid PostgreSQL coordination namespace"
        );
        Ok(())
    }
}

#[derive(Clone)]
pub struct Cluster {
    client: reqwest::Client,
    token: String,
    config: Config,
}

fn token(key: &str) -> Result<String> {
    let value = std::env::var(key).context("Missing coordination token")?;
    ensure!(
        (32..=128).contains(&value.len())
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
        "Invalid token"
    );
    Ok(value)
}

impl Cluster {
    pub(crate) fn watch_storage(&self) -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
        self.config.postgres_namespace.as_ref()?;
        Some(storage_health::watch(self.clone()))
    }
    pub(crate) fn forwarded_address(&self) -> Option<gateway::ForwardedAddress> {
        self.config
            .gateway
            .as_ref()
            .map(|_| gateway::ForwardedAddress::new(&self.token))
    }

    pub fn new(config: &Option<Config>) -> Result<Option<Self>> {
        let Some(config) = config else {
            return Ok(None);
        };
        ensure!(
            config.address.ip().is_loopback() && config.address.port() != 0 && !config.id.is_nil(),
            "Invalid coordinator"
        );
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()?;
        Ok(Some(Self {
            client,
            token: token("HARNESS_CLUSTER_TOKEN")?,
            config: config.clone(),
        }))
    }

    pub fn identity(&self, player: Uuid, session: Uuid) -> Identity {
        Identity {
            player,
            session,
            proxy: self.config.id,
        }
    }

    pub async fn call(&self, request: Request) -> Result<Reply> {
        let admin = matches!(request, Request::Moderate { .. } | Request::List);
        let key = if admin {
            token("HARNESS_ADMIN_TOKEN")?
        } else {
            self.token.clone()
        };
        let path = if admin { "admin" } else { "lease" };
        let endpoint = format!("http://{}/{path}", self.config.address);
        let repeatable = matches!(request, Request::Heartbeat { .. } | Request::List);
        let mut retries = 0;
        let response = loop {
            match self
                .client
                .post(&endpoint)
                .bearer_auth(&key)
                .json(&request)
                .send()
                .await
            {
                Ok(response) => break response.error_for_status()?,
                Err(error) if retries < 4 && error.is_connect() => {}
                Err(error)
                    if retries == 0 && repeatable && (error.is_request() || error.is_timeout()) => {
                }
                Err(error) => return Err(error.into()),
            }
            retries += 1;
            tokio::time::sleep(Duration::from_millis(150)).await;
        };
        let reply: Reply = response.json().await?;
        if let Some(message) = &reply.denied {
            anyhow::bail!("{message}");
        }
        Ok(reply)
    }
}

pub async fn cli(config: &crate::config::Config, action: &str, args: Vec<String>) -> Result<()> {
    let cluster = Cluster::new(&config.cluster)?.context("Cluster not configured")?;
    if matches!(action, "coordinator" | "gateway") {
        let standby = args.iter().any(|argument| argument == "--standby");
        let independent = args.iter().any(|argument| argument == "--control-only");
        ensure!(
            args.iter().all(|argument| argument == "--standby"
                || (action == "coordinator" && argument == "--control-only")),
            "Expected coordinator [--control-only] [--standby] or gateway [--standby]"
        );
        if action == "coordinator" {
            return service::serve(&cluster.config, independent, standby).await;
        }
        let settings = cluster
            .config
            .gateway
            .as_ref()
            .context("Gateway not configured")?;
        if let Some(gateway) =
            gateway::Gateway::bind(settings, cluster.config.address, &cluster.token, standby)
                .await?
        {
            return gateway.serve().await;
        }
        return Ok(());
    }
    let request = match args.as_slice() {
        [] if action == "presence" => Request::List,
        [operator, command, player, argument, seconds] if action == "moderate" => {
            Request::Moderate {
                operator: operator.clone(),
                command: command.clone(),
                player: player.parse()?,
                argument: argument.clone(),
                seconds: seconds.parse()?,
            }
        }
        _ => anyhow::bail!("Expected moderate <operator> <action> <UUID> <argument> <seconds>"),
    };
    let result = cluster.call(request).await?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
