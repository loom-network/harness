use crate::config::Config;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
pub struct Health {
    pub id: String,
    #[serde(default)]
    pub adapter: crate::config::Adapter,
    pub boot: Uuid,
    pub protocol: u32,
    pub capabilities: Vec<String>,
    pub ready: bool,
    pub draining: bool,
    pub players: u32,
    pub capacity: u32,
    pub reserved: u32,
    pub online: Vec<Uuid>,
    #[serde(default)]
    pub operators: Vec<Uuid>,
    pub tps: f64,
    pub mspt: f64,
    pub p95: f64,
    pub workers: u32,
    pub peak: u32,
    pub queue: u32,
    #[serde(rename = "workerCpuNanos")]
    pub worker_cpu_nanos: u64,
    #[serde(rename = "configuredWorkers")]
    pub configured_workers: u32,
    #[serde(rename = "overloadedRegions")]
    pub overloaded_regions: u32,
    #[serde(rename = "stateProfile", default)]
    pub state_profile: Option<String>,
    #[serde(rename = "requiredPack", default)]
    pub required_pack: Option<Pack>,
    pub spawns: Vec<SpawnPoint>,
    #[serde(skip)]
    pub(crate) observed_from: Option<Instant>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Pack {
    pub id: Uuid,
    pub url: String,
    pub hash: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct SpawnPoint {
    pub name: String,
    pub dimension: String,
    pub region: i64,
    pub ready: bool,
    pub capacity: u32,
    pub occupied: u32,
    pub p95: f64,
    pub overloaded: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Admission {
    pub boot: Uuid,
    pub ticket: Uuid,
    pub session: Uuid,
    pub generation: u64,
    pub player: Uuid,
    pub name: String,
    pub properties: Vec<Property>,
    pub spawn: Option<String>,
    pub region: i64,
}

#[derive(Clone)]
struct Sample {
    health: Health,
    received: Instant,
    pressure: f64,
}

#[derive(Clone)]
pub struct Network {
    pub config: Arc<Config>,
    pub revision: u64,
    pub cluster: Option<crate::cluster::Cluster>,
    pub extensions: crate::extensions::Extensions,
    pub commands: Arc<harness_commands::Dispatcher>,
    pub telemetry: crate::operations::telemetry::Telemetry,
    pub(crate) http: reqwest::Client,
    pub(super) local_packs: Arc<super::packs::LocalPacks>,
    pub(super) instances: super::instances::Instances,
    samples: Arc<RwLock<HashMap<String, Sample>>>,
    pub evacuations: Arc<tokio::sync::Semaphore>,
    pub(super) journal: Option<super::recovery::Journal>,
}

impl Network {
    pub fn new(config: Config) -> Result<Self> {
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()?;
        let extensions = crate::extensions::Extensions::load_with_store(
            &config.extensions,
            config.addon_dir.as_deref(),
            config.store.clone(),
        )?;
        let commands = crate::proxy::commands::tree(&extensions)?;
        Ok(Self {
            cluster: crate::cluster::Cluster::new(&config.cluster)?,
            extensions,
            commands: Arc::new(commands),
            config: Arc::new(config),
            revision: 1,
            telemetry: Default::default(),
            journal: None,
            http,
            local_packs: Default::default(),
            instances: Default::default(),
            samples: Default::default(),
            evacuations: Arc::new(tokio::sync::Semaphore::new(4)),
        })
    }

    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        id: &str,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let server = self.config.servers.get(id).context("Unknown server")?;
        let response = self
            .http
            .post(format!("http://{}{path}", server.control))
            .bearer_auth(&server.secret)
            .json(body)
            .send()
            .await?
            .error_for_status()?;
        ensure!(
            response.content_length().is_some_and(|n| n < 1_048_576),
            "Invalid control response"
        );
        Ok(response.json().await?)
    }

    pub async fn health(&self, id: &str) -> Result<Health> {
        let started = Instant::now();
        let mut health: Health = self.post(id, "/health", &()).await?;
        health.observed_from = Some(started);
        ensure!(
            health.id == id
                && health.adapter == self.config.servers[id].adapter
                && health.protocol == 767
                && health.capabilities.iter().any(|c| c == "tickets")
                && (health.adapter != crate::config::Adapter::Paper
                    || health
                        .capabilities
                        .iter()
                        .any(|c| c == "velocity_forwarding")),
            "Incompatible backend {id}"
        );
        Ok(health)
    }

    pub async fn action(&self, id: &str, path: &str, admission: &Admission) -> Result<()> {
        let status: String = self.post(id, path, admission).await?;
        ensure!(status == "ok", "{status}");
        Ok(())
    }

    pub fn next(&self, config: Config) -> Result<Self> {
        let mut next = self.clone();
        next.extensions = crate::extensions::Extensions::load_with_store(
            &config.extensions,
            config.addon_dir.as_deref(),
            config.store.clone(),
        )?;
        next.commands = Arc::new(crate::proxy::commands::tree(&next.extensions)?);
        next.revision = self
            .revision
            .checked_add(1)
            .context("Revision limit reached")?;
        next.config = Arc::new(config);
        if self.config.servers.len() != next.config.servers.len()
            || self
                .config
                .servers
                .keys()
                .any(|id| !self.same_backend(&next, id))
        {
            let samples = self
                .samples
                .read()
                .unwrap()
                .iter()
                .filter(|(id, _)| self.same_backend(&next, id))
                .map(|(id, sample)| (id.clone(), sample.clone()))
                .collect();
            next.samples = Arc::new(RwLock::new(samples));
        }
        Ok(next)
    }

    pub fn same_backend(&self, other: &Self, id: &str) -> bool {
        self.config
            .servers
            .get(id)
            .zip(other.config.servers.get(id))
            .is_some_and(|(a, b)| {
                a.address == b.address
                    && a.control == b.control
                    && a.secret == b.secret
                    && a.adapter == b.adapter
                    && a.forwarding_secret == b.forwarding_secret
            })
    }

    pub fn record(&self, health: Health) {
        let mut samples = self.samples.write().unwrap();
        let received = Instant::now();
        if samples
            .get(&health.id)
            .is_some_and(|sample| sample.health.observed_from > health.observed_from)
        {
            return;
        }
        let old = samples
            .get(&health.id)
            .filter(|s| s.health.boot == health.boot);
        let utilization = old.map_or(0.0, |sample| {
            let elapsed = received.duration_since(sample.received).as_nanos().max(1);
            let used = health
                .worker_cpu_nanos
                .saturating_sub(sample.health.worker_cpu_nanos);
            (used as f64 / elapsed as f64 / f64::from(health.configured_workers.max(1))).min(1.0)
        });
        let pressure = health.p95
            + 2.0 * f64::from(health.queue)
            + (20.0 - health.tps).max(0.0) * 5.0
            + f64::from(health.overloaded_regions.min(10)) * 2.0
            + utilization * 10.0;
        let pressure = old.map_or(pressure, |s| s.pressure * 0.8 + pressure * 0.2);
        samples.insert(
            health.id.clone(),
            Sample {
                health,
                received,
                pressure,
            },
        );
    }

    pub fn sample(&self, id: &str) -> Option<(Health, f64)> {
        self.sample_with_age(id, Duration::from_secs(3))
    }

    pub fn sample_with_age(&self, id: &str, max_age: Duration) -> Option<(Health, f64)> {
        self.samples
            .read()
            .unwrap()
            .get(id)
            .filter(|s| s.received.elapsed() < max_age)
            .map(|s| (s.health.clone(), s.pressure))
    }
}
