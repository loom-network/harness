mod chat;
pub(crate) mod commands;
mod events;
mod group;
mod handoff;
mod http;
mod login;
mod packs;
mod session;
mod suggestions;
mod tick;
mod ui;
mod waiting;
mod world;
use crate::{
    operations::telemetry,
    protocol::{
        auth,
        client::{ClientLink, ClientProtocol},
        configuration, packet, wire,
    },
    routing::{backend, control, runtime},
};
use anyhow::{Result, ensure};
use auth::Authenticator;
use backend::Player;
use harness_extension_api::Event;

use control::Network;
use packet::{Fields, string, text};
use runtime::Runtime;
use session::Session;
use std::collections::HashSet;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use telemetry::Telemetry;
use tokio::net::TcpStream;
use tokio::sync::watch;

use tokio::time::timeout;
use uuid::Uuid;
use wire::Wire;

#[derive(Clone)]
pub struct Proxy {
    runtime: Runtime,
    auth: Authenticator,
    forwarded_address: Option<crate::cluster::gateway::ForwardedAddress>,
    active: Arc<Mutex<HashSet<Uuid>>>,
    shutdown: watch::Receiver<bool>,
}

struct SessionGuard {
    cluster: Option<(crate::cluster::Cluster, harness_coordination::Identity)>,
    active: Arc<Mutex<HashSet<Uuid>>>,
    player: Uuid,
    telemetry: Telemetry,
    pending_login: Option<(Network, Player)>,
}

impl SessionGuard {
    async fn cancel_login(&mut self) {
        if let Some((network, player)) = self.pending_login.take() {
            network.event(&player, Event::Disconnect, "", "").await;
        }
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        if let Some((network, player)) = self.pending_login.take() {
            // Cancellation can drop the future in the middle of a login callback.
            tokio::spawn(async move {
                network.event(&player, Event::Disconnect, "", "").await;
            });
        }
        if let Some((cluster, id)) = self.cluster.take() {
            tokio::spawn(async move {
                let _ = cluster
                    .call(harness_coordination::Request::Release { id })
                    .await;
            });
        }
        self.telemetry.disconnect(self.player);
        self.active.lock().unwrap().remove(&self.player);
    }
}

impl Proxy {
    pub fn new(runtime: Runtime, shutdown: watch::Receiver<bool>) -> Result<Self> {
        let forwarded_address = runtime
            .snapshot()
            .cluster
            .as_ref()
            .and_then(crate::cluster::Cluster::forwarded_address);
        Ok(Self {
            runtime,
            auth: Authenticator::new()?,
            forwarded_address,
            active: Default::default(),
            shutdown,
        })
    }
    pub async fn connect(&self, mut socket: TcpStream) -> Result<()> {
        let peer_ip = if let Some(forwarding) = &self.forwarded_address {
            timeout(Duration::from_secs(5), forwarding.read(&mut socket)).await??
        } else {
            socket.peer_addr()?.ip()
        };
        let mut wire = Wire::new(socket)?;
        let handshake = timeout(Duration::from_secs(5), wire.read()).await??;
        let mut fields = Fields::new(&handshake);
        ensure!(fields.byte()? == 0, "Expected handshake");
        let version = fields.int()?;
        let address = fields.string(if version >= 778 { 4096 } else { 255 })?;
        let host = if version >= 778 {
            address.split_once('?').map_or(address, |(host, _)| host)
        } else {
            address
        };
        ensure!(host.len() <= 255, "Invalid handshake hostname");
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        fields.take(2)?;
        let state = fields.int()?;
        fields.finish()?;
        if state == 1 {
            return timeout(
                Duration::from_secs(5),
                self.status(&mut wire, &host, version),
            )
            .await?;
        }
        ensure!(
            state == 2 || (state == 3 && self.runtime.snapshot().cluster.is_some()),
            "Unsupported connection state"
        );
        let network = self.runtime.snapshot();
        let mut trace = network.telemetry.begin(network.revision, "login", "");
        if let Ok(version) = u32::try_from(version) {
            trace.protocol(version);
        }
        if self
            .runtime
            .draining
            .load(std::sync::atomic::Ordering::Acquire)
        {
            let failure = login::rejection(&network, "login.draining", trace.id());
            trace.finish(false, "Proxy is draining");
            return wire.send(&failure).await;
        }
        let Some(protocol) =
            ClientProtocol::from_handshake(version, &network.config.experimental_protocols)
        else {
            let failure = login::rejection(&network, "login.version", trace.id());
            trace.finish(false, "Unsupported client protocol");
            return wire.send(&failure).await;
        };
        let mut guard = None;
        let result = timeout(
            Duration::from_secs(20),
            self.login(
                (&mut wire, protocol, peer_ip),
                &host,
                &network,
                &mut trace,
                &mut guard,
            ),
        )
        .await;
        if !matches!(result, Ok(Ok(_)))
            && let Some(mut failed) = guard.take()
        {
            failed.cancel_login().await;
        }
        let (mut player, prepared) = match result {
            Ok(Ok(value)) => value,
            Ok(Err(error)) => {
                let trace_id = trace.id();
                trace.finish(false, &error.to_string());
                eprintln!("Login rejected [{}]: {error:#}", trace_id);
                let reason = match error.to_string().as_str() {
                    _ if error.is::<crate::routing::instances::Warming>() => "login.warming",
                    "No eligible server available" => "login.unavailable",
                    "Duplicate session" => "login.duplicate",
                    _ => "login.failed",
                };
                return wire
                    .send(&login::rejection(&network, reason, trace_id))
                    .await;
            }
            Err(_) => {
                let failure = login::rejection(&network, "login.timeout", trace.id());
                trace.finish(false, "Login timed out");
                return wire.send(&failure).await;
            }
        };
        let mut client = ClientLink::new(wire, protocol);
        let id = prepared.id.clone();
        let admission = prepared.admission.clone();
        trace.stage("configuration");
        let result = timeout(
            Duration::from_secs(20),
            configuration::configure(&mut client, &mut player, prepared, false),
        )
        .await;
        let backend = match result {
            Ok(Ok(backend)) => backend,
            failure => {
                trace.finish(false, "Configuration failed or timed out");
                if let Some(mut failed) = guard.take() {
                    failed.cancel_login().await;
                }
                network.cancel_prepare(&id, &admission).await?;
                return failure?.map(|_| ());
            }
        };
        if let Some(guard) = guard.as_mut() {
            guard.pending_login = None;
        }
        trace.finish(true, "");
        network.telemetry.connect(&player, &backend);
        let waiting = player.waiting.take().map(waiting::WaitingRoute::from_queue);
        let mut session = Session {
            runtime: self.runtime.clone(),
            network,
            client,
            player,
            backend,
            last_move: Instant::now(),
            recover_on_reconnect: false,
            waiting,
            backend_tree: None,
            suggestions: Default::default(),
            ui: Default::default(),
            shutdown: self.shutdown.clone(),
        };
        session.network.refresh_permissions(&session.backend).await;
        let joined = session
            .network
            .event(&session.player, Event::Joined, &session.backend.id, "")
            .await;
        let result = session.run(joined).await;
        session
            .network
            .event(&session.player, Event::Disconnect, &session.backend.id, "")
            .await;
        if !session.recover_on_reconnect
            && let Err(error) = session
                .network
                .close_route(&session.backend.id, &session.backend.admission)
                .await
        {
            eprintln!(
                "Retaining {} for recovery: {error:#}",
                session.player.profile.name
            );
        }
        result
    }

    async fn status(&self, wire: &mut Wire, host: &str, version: usize) -> Result<()> {
        ensure!(wire.read().await? == [0], "Invalid status request");
        let network = self.runtime.snapshot();
        let protocol =
            ClientProtocol::from_handshake(version, &network.config.experimental_protocols)
                .unwrap_or(ClientProtocol::Java1211);
        let route = network.route(host);
        let online = self.active.lock().unwrap().len();
        let max: u32 = network
            .config
            .servers
            .keys()
            .filter_map(|id| network.sample(id))
            .map(|(health, _)| health.capacity)
            .sum();
        let json = serde_json::json!({
            "version":{"name":protocol.name(),"protocol":protocol.version()},
            "players":{"max":max,"online":online},
            "description":{"text":format!("Harness | {route}")},
            "enforcesSecureChat":false
        });
        let mut response = vec![0];
        string(&json.to_string(), &mut response);
        wire.send(&response).await?;
        let ping = wire.read().await?;
        ensure!(ping[0] == 1 && ping.len() == 9, "Invalid ping");
        wire.send(&ping).await
    }
}
