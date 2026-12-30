pub(crate) mod gateway;
mod service;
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
    pub state: PathBuf,
    pub id: Uuid,
    pub replacement: Option<SocketAddr>,
    pub gateway: Option<gateway::Config>,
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
        let response = self
            .client
            .post(format!("http://{}/{path}", self.config.address))
            .bearer_auth(key)
            .json(&request)
            .send()
            .await?
            .error_for_status()?;
        let reply: Reply = response.json().await?;
        if let Some(message) = &reply.denied {
            anyhow::bail!("{message}");
        }
        Ok(reply)
    }
}

pub async fn cli(config: &crate::config::Config, action: &str, args: Vec<String>) -> Result<()> {
    let cluster = Cluster::new(&config.cluster)?.context("Cluster not configured")?;
    if action == "coordinator" {
        return service::serve(&cluster.config).await;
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
