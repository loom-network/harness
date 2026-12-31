use crate::config::Config;
use crate::config::server_list::ServerList;
use crate::routing::control::{Admission, Health, Network};
use anyhow::{Result, ensure};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinSet;

#[derive(Clone)]
pub struct Runtime {
    pub audience: super::audience::Registry,
    pub draining: Arc<std::sync::atomic::AtomicBool>,
    gateway_peer: Option<Arc<std::sync::atomic::AtomicBool>>,
    coordination_ready: Option<Arc<std::sync::atomic::AtomicBool>>,
    current: watch::Sender<Network>,
    pub web: harness_web::Web,
    pub(crate) maintenance: super::maintenance::Queue,
    path: Arc<str>,
    pub(crate) reload_lock: Arc<Mutex<()>>,
}

impl Runtime {
    pub async fn new(path: &str, config: Config) -> Result<Self> {
        let gateway_peer = config
            .cluster
            .as_ref()
            .and_then(|cluster| {
                cluster
                    .gateway
                    .as_ref()
                    .map(|gateway| gateway.watch_peer(cluster.address, config.listen))
            })
            .transpose()?;
        let mut network = Network::new(config)?;
        let coordination_ready = network
            .cluster
            .as_ref()
            .and_then(crate::cluster::Cluster::watch_storage);
        if network.cluster.is_none() {
            network.journal = Some(super::recovery::Journal::open(
                std::path::Path::new(path).with_extension("handoffs"),
            )?);
        }
        network.extensions.prepare_storage().await?;
        let web = harness_web::Web::default();
        let (current, receiver) = watch::channel(network);
        let audience = super::audience::Registry::default();
        let runtime = Self {
            audience,
            draining: Default::default(),
            gateway_peer,
            coordination_ready,
            current,
            web,
            maintenance: Default::default(),
            path: path.into(),
            reload_lock: Default::default(),
        };
        runtime.host(&runtime.snapshot()).await?;
        tokio::spawn(super::scheduler::run(
            receiver.clone(),
            runtime.audience.clone(),
        ));
        tokio::spawn(monitor(receiver));
        Ok(runtime)
    }

    async fn host(&self, network: &Network) -> Result<()> {
        for (owner, app) in &network.config.web.apps {
            ensure!(
                !app.network || network.extensions.has_web_api(owner),
                "Missing web capability for {owner}"
            );
        }
        self.web
            .apply(
                &network.config.web,
                network.extensions.web_apps(),
                |owner, port| crate::operations::web::router(self.clone(), owner, port),
            )
            .await
    }

    pub fn snapshot(&self) -> Network {
        self.current.borrow().clone()
    }

    pub(crate) fn replacement_ready(&self) -> bool {
        self.gateway_peer
            .as_ref()
            .is_none_or(|ready| ready.load(Ordering::Acquire))
    }

    pub(crate) fn accepting_connections(&self) -> bool {
        !self.draining.load(Ordering::Acquire)
            && self
                .coordination_ready
                .as_ref()
                .is_none_or(|ready| ready.load(Ordering::Acquire))
    }

    pub(crate) fn claim_maintenance(
        &self,
        server: &str,
        admission: &Admission,
    ) -> Option<super::maintenance::Move> {
        let _lock = self.reload_lock.try_lock().ok()?;
        let (health, _) = self
            .snapshot()
            .sample_with_age(server, Duration::from_secs(15))?;
        if !health.draining || health.boot != admission.boot {
            return None;
        }
        Some(self.maintenance.next(server, admission))
    }

    pub(crate) async fn set_drain(
        &self,
        server: &str,
        action: &str,
        manual: bool,
    ) -> Result<Health> {
        let _lock = self.reload_lock.lock().await;
        let network = self.snapshot();
        let health = network.health(server).await?;
        if manual && action == "drain" {
            // A timeout can occur after Loom applied the drain. Keep the hold
            // until an operator confirms reopening or this boot ends.
            self.maintenance.manual(server, health.boot);
        }
        let current = network.set_draining(health, action).await?;
        if !manual || action == "reopen" {
            self.maintenance.clear(server);
        }
        Ok(current)
    }

    pub(crate) async fn evacuate(
        &self,
        server: &str,
        target: &str,
        limit: usize,
    ) -> Result<(usize, usize)> {
        let _lock = self.reload_lock.lock().await;
        let network = self.snapshot();
        let (source, destination) =
            tokio::try_join!(network.health(server), network.health(target))?;
        network.record(source.clone());
        network.record(destination.clone());
        self.maintenance
            .batch(&network, &source, &destination, limit)
    }

    pub(crate) async fn restart_managed(&self, server: &str, boot: uuid::Uuid) -> Result<Health> {
        let (network, startup) = {
            let _lock = self.reload_lock.lock().await;
            let network = self.snapshot();
            let startup = network.restart_instance(server, boot).await?;
            self.maintenance.clear(server);
            (network, startup)
        };
        network.wait_for_restart(server, boot, startup).await
    }

    pub async fn reload(&self) -> Result<u64> {
        let _lock = self.reload_lock.lock().await;
        self.reload_locked().await
    }

    pub(crate) async fn update_server_list(
        &self,
        revision: u64,
        settings: ServerList,
    ) -> Result<Option<u64>> {
        let _lock = self.reload_lock.lock().await;
        let mut next = self.snapshot();
        if next.revision != revision {
            return Ok(None);
        }
        next.revision = revision
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("Revision limit reached"))?;
        settings.save(&next.config.store.base)?;
        Arc::make_mut(&mut next.config).server_list = settings;
        self.current.send_replace(next);
        Ok(Some(revision + 1))
    }

    pub(crate) async fn reload_locked(&self) -> Result<u64> {
        let path = self.path.clone();
        let config = tokio::task::spawn_blocking(move || Config::load(&path)).await??;
        let previous = self.snapshot();
        ensure!(
            config.listen == previous.config.listen
                && config.admin_listen == previous.config.admin_listen
                && config.cluster == previous.config.cluster
                && config.store == previous.config.store
                && config.offline_fixture == previous.config.offline_fixture,
            "Listener, storage or authentication changes require restart"
        );
        let source = previous.clone();
        let next = tokio::task::spawn_blocking(move || source.next(config)).await??;
        next.extensions.prepare_storage().await?;
        for id in previous.config.servers.keys() {
            let managed = previous.config.servers[id].on_demand.as_ref();
            let next_managed = next
                .config
                .servers
                .get(id)
                .and_then(|server| server.on_demand.as_ref());
            if managed.is_some() {
                ensure!(
                    managed == next_managed && previous.same_backend(&next, id),
                    "Restart Harness to change the managed instance {id}"
                );
            }
            if !previous.same_backend(&next, id) {
                ensure!(
                    previous
                        .sample(id)
                        .is_some_and(|(health, _)| health.draining
                            && health.players == 0
                            && health.reserved == 0),
                    "Drain {id} before changing its endpoint or credentials"
                );
            }
        }
        self.host(&next).await?;
        let revision = next.revision;
        self.current.send_replace(next);
        Ok(revision)
    }
}

async fn monitor(mut receiver: watch::Receiver<Network>) {
    loop {
        let network = receiver.borrow_and_update().clone();
        let mut polls = JoinSet::new();
        for id in network.config.servers.keys() {
            let id = id.clone();
            let network = network.clone();
            polls.spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(500));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    interval.tick().await;
                    let health = network.health(&id).await.ok();
                    if let Some(health) = &health {
                        network.record(health.clone());
                    }
                    if network.config.servers[&id].on_demand.is_some() {
                        network
                            .instances
                            .observe(&network, &id, health.as_ref())
                            .await;
                    }
                }
            });
        }
        if receiver.changed().await.is_err() {
            break;
        }
        polls.shutdown().await;
    }
}
