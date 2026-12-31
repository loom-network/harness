mod catalog;
mod channel;
mod dependencies;
mod discovery;
mod dispatch;
mod documents;
mod indexes;
mod metrics;
mod pages;
mod presence;
mod process;
mod registry;
mod sandbox;
mod schedule;
mod services;
mod settings;
mod storage;
pub use storage::import as import_legacy;
#[cfg(test)]
mod tests;
mod transactions;

use anyhow::{Context, Result, ensure};
use harness_extension_api::{Extension, Input, Output, VERSION};
use serde::Deserialize;
use std::{collections::HashSet, path::PathBuf, sync::Arc};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    name: String,
    #[serde(skip)]
    assets: Option<PathBuf>,
    settings: Option<settings::Schema>,
    web: Option<harness_web::Declaration>,
    #[serde(default)]
    pages: Vec<pages::Page>,
    #[serde(skip)]
    project: Option<PathBuf>,
    #[serde(default)]
    lang: harness_ui::lang::Locales,
    #[serde(skip)]
    catalog: harness_ui::lang::Catalog,
    #[serde(skip)]
    config: Option<serde_json::Value>,
    version: u8,
    module: Option<PathBuf>,
    java_host: Option<PathBuf>,
    state: Option<PathBuf>,
    #[serde(skip)]
    store: Option<harness_store::Store>,
    #[serde(default)]
    commands: Vec<String>,
    #[serde(default)]
    command_tree: Vec<harness_commands::Node>,
    #[serde(default)]
    capabilities: HashSet<String>,
    #[serde(default)]
    subscriptions: HashSet<String>,
    #[serde(default)]
    jobs: Vec<schedule::Job>,
    #[serde(default)]
    provides: std::collections::BTreeMap<String, u16>,
    #[serde(default)]
    service_consumers: std::collections::BTreeMap<String, HashSet<String>>,
    #[serde(default)]
    requires: std::collections::BTreeMap<String, u16>,
    #[serde(default)]
    addon_dependencies: dependencies::Dependencies,
}

#[derive(Clone)]
struct Plugin {
    descriptor: Descriptor,
    handler: Arc<dyn Extension>,
    metrics: Arc<metrics::Metrics>,
    transaction: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Clone, Default)]
pub struct Extensions {
    plugins: Vec<Plugin>,
}

impl Extensions {
    pub fn load(descriptors: &[Descriptor], directory: Option<&std::path::Path>) -> Result<Self> {
        let mut config = harness_store::Config::default();
        if let Some(path) = directory {
            config.path = Some(path.join("data/harness.sqlite"));
        }
        Self::load_with_store(descriptors, directory, config)
    }

    pub fn load_with_store(
        descriptors: &[Descriptor],
        directory: Option<&std::path::Path>,
        config: harness_store::Config,
    ) -> Result<Self> {
        let store = harness_store::Store::new(config)?;
        let mut plugins = directory
            .map(discovery::discover)
            .transpose()?
            .unwrap_or_default();
        for descriptor in descriptors {
            let path = descriptor.module.as_ref().context("Missing module")?;
            let handler: Arc<dyn Extension> = match descriptor.java_host.as_ref() {
                Some(host) => Arc::new(process::Runtime::load(process::Launcher::Java {
                    module: path.clone(),
                    host: host.clone(),
                })?),
                None => Arc::new(sandbox::Sandbox::load(path)?),
            };
            plugins.push(Plugin {
                descriptor: descriptor.clone(),
                metrics: Default::default(),
                transaction: Default::default(),
                handler,
            });
        }
        let mut names = HashSet::new();
        let mut commands = HashSet::new();
        for plugin in &mut plugins {
            let descriptor = &mut plugin.descriptor;
            if descriptor.capabilities.contains("storage") {
                descriptor.store = Some(store.clone());
            }
            pages::validate(descriptor)?;
            if let Some(web) = &descriptor.web {
                web.validate()?;
                ensure!(
                    descriptor.project.is_some(),
                    "Web requires a discovered addon project"
                );
            }
            descriptor
                .commands
                .extend(descriptor.command_tree.iter().map(|node| node.name.clone()));
            ensure!(
                descriptor.version == VERSION && names.insert(descriptor.name.clone()),
                "Duplicate or incompatible extension {}",
                descriptor.name
            );
            ensure!(
                descriptor.capabilities.iter().all(|name| matches!(
                    name.as_str(),
                    "events"
                        | "routing"
                        | "messages"
                        | "groups"
                        | "cancel"
                        | "storage"
                        | "ui"
                        | "network"
                        | "timers"
                        | "services"
                        | "loom"
                        | "http"
                        | "presence"
                        | "web"
                )),
                "Unknown extension capability"
            );
            ensure!(
                descriptor.subscriptions.len() <= 64
                    && descriptor
                        .subscriptions
                        .iter()
                        .all(|topic| descriptor.capabilities.contains("services")
                            && harness_extension_api::valid_topic(topic)),
                "Invalid addon topic"
            );
            let mut jobs = HashSet::new();
            ensure!(descriptor.jobs.len() <= 16, "Too many jobs");
            for job in &descriptor.jobs {
                ensure!(
                    descriptor.capabilities.contains("timers") && jobs.insert(&job.id),
                    "Invalid job"
                );
                job.validate()?;
            }
            for name in &descriptor.commands {
                ensure!(
                    !matches!(name.as_str(), "hub" | "server" | "mode" | "help")
                        && !name.is_empty()
                        && name.bytes().all(|b| b.is_ascii_lowercase()
                            || b.is_ascii_digit()
                            || matches!(b, b'_' | b'-'))
                        && commands.insert(name.clone()),
                    "Invalid or duplicate extension command {name} in {}",
                    descriptor.name
                );
            }
            ensure!(
                descriptor.state.is_none() || descriptor.capabilities.contains("storage"),
                "A legacy state path requires the storage capability"
            );
        }
        ensure!(
            plugins
                .iter()
                .filter(|p| p.descriptor.capabilities.contains("presence"))
                .count()
                <= 1,
            "Only one presence provider may be installed"
        );
        services::order(&mut plugins)?;
        Ok(Self { plugins })
    }

    pub async fn prepare_storage(&self) -> Result<()> {
        for plugin in &self.plugins {
            let descriptor = &plugin.descriptor;
            if let Some(store) = &descriptor.store {
                store.database().await?;
                storage::import(store, &descriptor.name, descriptor.state.as_deref()).await?;
            }
        }
        Ok(())
    }
}
impl Plugin {
    async fn handle(&self, mut input: Input) -> Result<Output> {
        input
            .lang
            .extend(self.descriptor.catalog.entries(input.locale.as_deref()));
        let handler = self.handler.clone();
        let store = self.descriptor.store.clone();
        let name = self.descriptor.name.clone();
        let start = std::time::Instant::now();
        let transaction = self.transaction.clone();
        let timeout = if store.is_some() {
            handler.deadline().max(std::time::Duration::from_secs(1))
        } else {
            handler.deadline()
        };
        let deadline = start + timeout;
        let task = async move {
            let guard = if store.is_some() {
                Some(transaction.lock_owned().await)
            } else {
                None
            };
            tokio::task::spawn_blocking(move || {
                let _guard = guard;
                storage::call(store, &name, handler.as_ref(), input, deadline)
            })
            .await
        };
        let result = tokio::time::timeout(timeout, task).await;
        let timed_out = result.is_err()
            || matches!(
                &result, Ok(Ok(Err(error))) if error.to_string() == harness_extension_api::DEADLINE_EXCEEDED
            );
        self.metrics
            .record(start, !matches!(result, Ok(Ok(Ok(_)))), timed_out);
        result??
    }
}
