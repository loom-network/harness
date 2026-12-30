mod address;
mod health;

use crate::Limits;
pub(crate) use address::ForwardedAddress;
use anyhow::{Result, ensure};
use health::Probe;
pub(crate) use health::Readiness;
use serde::Deserialize;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    pub(crate) listen: SocketAddr,
    pub(crate) proxies: Vec<Node>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Node {
    pub(crate) game: SocketAddr,
    pub(crate) admin: SocketAddr,
}

impl Config {
    pub(crate) fn validate(&self, coordinator: SocketAddr, offline_fixture: bool) -> Result<()> {
        ensure!(
            self.listen.port() > 0 && (!offline_fixture || self.listen.ip().is_loopback()),
            "Invalid gateway listener"
        );
        ensure!(
            (1..=2).contains(&self.proxies.len()),
            "A gateway needs one or two local proxies"
        );
        let mut ports = HashSet::from([self.listen.port()]);
        ensure!(
            ports.insert(coordinator.port()),
            "Gateway and coordinator ports must differ"
        );
        for node in &self.proxies {
            for address in [node.game, node.admin] {
                ensure!(
                    address.ip().is_loopback()
                        && address.port() > 0
                        && ports.insert(address.port()),
                    "Gateway game and admin listeners need distinct loopback ports"
                );
            }
        }
        Ok(())
    }

    pub(crate) fn contains(&self, game: SocketAddr, admin: Option<SocketAddr>) -> bool {
        self.proxies
            .iter()
            .any(|node| node.game == game && Some(node.admin) == admin)
    }

    pub(crate) fn watch_peer(
        &self,
        coordinator: SocketAddr,
        local: SocketAddr,
    ) -> Result<Arc<AtomicBool>> {
        let ready = Arc::new(AtomicBool::new(false));
        let Some(other) = self.proxies.iter().copied().find(|node| node.game != local) else {
            return Ok(ready);
        };
        let probe = Probe::new(coordinator, self.listen)?;
        let destination = ready.clone();
        tokio::spawn(async move {
            let mut updates = tokio::time::interval(Duration::from_millis(500));
            updates.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                updates.tick().await;
                destination.store(probe.accepting(other).await.is_some(), Ordering::Release);
            }
        });
        Ok(ready)
    }
}

pub(super) struct Gateway {
    listener: TcpListener,
    proxies: Arc<[Node]>,
    probe: Arc<Probe>,
    address: Arc<ForwardedAddress>,
}

impl Gateway {
    pub(super) async fn bind(
        config: &Config,
        coordinator: SocketAddr,
        token: &str,
        standby: bool,
    ) -> Result<Option<Self>> {
        let Some(listener) = super::failover::bind(config.listen, standby).await? else {
            return Ok(None);
        };
        let probe = Arc::new(Probe::new(coordinator, config.listen)?);
        eprintln!("Gateway listening on {}", listener.local_addr()?);
        Ok(Some(Self {
            listener,
            proxies: Arc::from(config.proxies.as_slice()),
            probe,
            address: Arc::new(ForwardedAddress::new(token)),
        }))
    }

    pub(super) async fn serve(self) -> Result<()> {
        let mut connections = JoinSet::new();
        let mut limits = Limits::default();
        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                accepted = self.listener.accept() => {
                    let (client, peer) = accepted?;
                    if connections.len() >= 512 || !limits.accept(peer.ip()) {
                        continue;
                    }
                    connections.spawn(relay(client, self.proxies.clone(), self.probe.clone(), self.address.clone()));
                }
                _ = connections.join_next(), if !connections.is_empty() => {}
                signal = &mut shutdown => return signal.map_err(Into::into),
            }
        }
    }
}

async fn relay(
    mut client: TcpStream,
    proxies: Arc<[Node]>,
    probe: Arc<Probe>,
    address: Arc<ForwardedAddress>,
) {
    let secondary = async {
        match proxies.get(1) {
            Some(node) => probe.accepting(*node).await,
            None => None,
        }
    };
    let (primary, secondary) = tokio::join!(probe.accepting(proxies[0]), secondary);
    for (node, readiness) in proxies.iter().zip([primary, secondary]) {
        let Some(readiness) = readiness else {
            continue;
        };
        if let Ok(Ok(mut proxy)) =
            tokio::time::timeout(Duration::from_millis(500), TcpStream::connect(node.game)).await
        {
            if readiness.forwarded_address && address.send(&mut proxy, &client).await.is_err() {
                continue;
            }
            let _ = tokio::io::copy_bidirectional(&mut client, &mut proxy).await;
            return;
        }
    }
}
