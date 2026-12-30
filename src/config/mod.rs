mod adapter;
mod endpoints;
mod managed;

pub use adapter::Adapter;
pub use managed::ManagedServer;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::net::SocketAddr;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub lobby: String,
    pub default_route: Option<String>,
    #[serde(default)]
    pub maintenance: Option<String>,
    #[serde(default)]
    pub offline_fixture: bool,
    #[serde(default)]
    pub experimental_protocols: Vec<usize>,
    pub admin_listen: Option<SocketAddr>,
    #[serde(default)]
    pub web: harness_web::Config,
    pub cluster: Option<crate::cluster::Config>,
    #[serde(default)]
    pub store: harness_store::Config,
    #[serde(skip)]
    pub addon_dir: Option<std::path::PathBuf>,
    #[serde(skip)]
    pub lang: harness_ui::lang::Catalog,
    #[serde(default)]
    pub extensions: Vec<crate::extensions::Descriptor>,
    #[serde(default)]
    pub ordered_routes: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub hosts: BTreeMap<String, String>,
    #[serde(default)]
    pub modes: BTreeMap<String, String>,
    #[serde(default)]
    pub groups: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub endpoints: BTreeMap<String, endpoints::Endpoint>,
    pub servers: BTreeMap<String, Server>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    #[serde(default)]
    pub tags: Vec<String>,
    pub address: SocketAddr,
    pub control: SocketAddr,
    pub secret: String,
    #[serde(default)]
    pub adapter: Adapter,
    pub forwarding_secret: Option<String>,
    #[serde(default)]
    pub fallback: Vec<String>,
    pub permission: Option<String>,
    #[serde(default)]
    pub required_channels: Vec<String>,
    #[serde(default)]
    pub reconnect_only: bool,
    #[serde(default)]
    pub placement: bool,
    pub on_demand: Option<ManagedServer>,
}

fn name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        let data = std::fs::read_to_string(path).context("Cannot read Harness configuration")?;
        let mut config: Self =
            toml::from_str(&data).map_err(|_| anyhow::anyhow!("Invalid Harness configuration"))?;
        config.store.base = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        config.addon_dir = Some(
            std::path::Path::new(path)
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("addons"),
        );
        let directory = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("lang");
        config.lang = harness_ui::lang::Catalog::core(Some(&directory))?;
        let base = std::path::absolute(&config.store.base)?;
        for settings in config
            .servers
            .values_mut()
            .filter_map(|server| server.on_demand.as_mut())
        {
            settings.resolve(&base);
        }
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.offline_fixture || self.listen.ip().is_loopback(),
            "Offline fixtures require loopback"
        );
        ensure!(
            self.experimental_protocols.iter().all(|&version| {
                crate::protocol::client::ClientProtocol::experimental(version).is_some()
            }),
            "Unknown experimental client protocol"
        );
        ensure!(
            (1..=128).contains(&self.servers.len()),
            "Expected 1 to 128 backends"
        );
        ensure!(self.servers.contains_key(&self.lobby), "Unknown lobby");
        if let Some(maintenance) = &self.maintenance {
            ensure!(
                self.servers.contains_key(maintenance),
                "Unknown maintenance server"
            );
        }
        let mut addresses = HashSet::from([self.listen]);
        if let Some(cluster) = &self.cluster {
            cluster.validate_storage()?;
            ensure!(
                cluster.address.ip().is_loopback() && addresses.insert(cluster.address),
                "Invalid cluster address"
            );
            if let Some(replacement) = cluster.replacement {
                ensure!(
                    replacement != self.listen
                        && replacement.port() != 0
                        && (!self.offline_fixture || replacement.ip().is_loopback()),
                    "Invalid proxy replacement"
                );
            }
            if let Some(gateway) = &cluster.gateway {
                gateway.validate(cluster.address, self.offline_fixture)?;
                ensure!(
                    gateway.contains(self.listen, self.admin_listen),
                    "Configure this proxy's game and admin listeners in the gateway"
                );
                addresses.insert(gateway.listen);
            }
        }
        if let Some(address) = self.admin_listen {
            ensure!(
                address.ip().is_loopback() && address.port() > 0 && addresses.insert(address),
                "Administration needs a distinct loopback address"
            );
        }
        for (name, app) in &self.web.apps {
            ensure!(
                !app.preview || app.network,
                "Preview requires network access"
            );
            let address = SocketAddr::from(([127, 0, 0, 1], app.port));
            ensure!(
                app.port > 0 && addresses.insert(address),
                "Expected a distinct loopback web port for {name}"
            );
        }
        for (id, server) in &self.servers {
            ensure!(name(id), "Invalid server name");
            server
                .adapter
                .validate(server.forwarding_secret.as_deref(), &server.secret)
                .with_context(|| format!("Invalid adapter for {id}"))?;
            if let Some(settings) = &server.on_demand {
                settings
                    .validate()
                    .with_context(|| format!("Invalid on-demand configuration for {id}"))?;
            }
            for address in [server.address, server.control] {
                ensure!(
                    address.ip().to_string() == "127.0.0.1"
                        && address.port() > 0
                        && addresses.insert(address),
                    "Expected distinct loopback endpoints for {id}"
                );
            }
            ensure!(
                (32..=128).contains(&server.secret.len())
                    && server
                        .secret
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
                "Invalid secret for {id}"
            );
            ensure!(
                server
                    .required_channels
                    .iter()
                    .all(|c| c.len() <= 256 && c.contains(':')),
                "Invalid required channel for {id}"
            );
        }
        for (group, members) in &self.groups {
            ensure!(
                name(group)
                    && !self.servers.contains_key(group)
                    && !members.is_empty()
                    && members.iter().all(|id| self.servers.contains_key(id)),
                "Invalid group {group}"
            );
        }
        for (route, list) in &self.ordered_routes {
            ensure!(
                name(route)
                    && !self.groups.contains_key(route)
                    && !self.servers.contains_key(route)
                    && !list.is_empty()
                    && list.iter().all(|id| self.servers.contains_key(id)),
                "Invalid ordered route {route}"
            );
        }
        for route in self
            .hosts
            .values()
            .chain(self.modes.values())
            .chain(&self.default_route)
        {
            ensure!(
                self.servers.contains_key(route)
                    || self.groups.contains_key(route)
                    || self.ordered_routes.contains_key(route),
                "Unknown route {route}"
            );
        }
        self.store.validate()?;
        for endpoint in self.endpoints.values() {
            endpoint.validate(self.offline_fixture)?;
        }
        let mut checked = HashSet::new();
        for id in self.servers.keys() {
            self.check_fallback(id, &mut HashSet::new(), &mut checked)?;
        }
        Ok(())
    }

    fn check_fallback<'a>(
        &'a self,
        id: &'a str,
        path: &mut HashSet<&'a str>,
        done: &mut HashSet<&'a str>,
    ) -> Result<()> {
        if done.contains(id) {
            return Ok(());
        }
        ensure!(path.insert(id), "Fallback loop at {id}");
        let server = self.servers.get(id).context("Unknown fallback")?;
        for next in &server.fallback {
            self.check_fallback(next, path, done)?;
        }
        path.remove(id);
        done.insert(id);
        Ok(())
    }
}
