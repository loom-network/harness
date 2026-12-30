mod cluster;
mod config;
mod extensions;
mod operations;
mod protocol;
mod proxy;
mod routing;
#[cfg(test)]
mod tests;
use anyhow::Result;
use config::Config;
use routing::control::Network;
use routing::runtime::Runtime;
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;
#[derive(Default)]
struct Limits {
    peers: HashMap<IpAddr, (Instant, usize)>,
}

impl Limits {
    fn accept(&mut self, peer: IpAddr) -> bool {
        let now = Instant::now();
        self.peers
            .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(10));
        if self.peers.len() >= 4096 && !self.peers.contains_key(&peer) {
            return false;
        }
        let count = &mut self.peers.entry(peer).or_insert((now, 0)).1;
        *count += 1;
        *count <= 32
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "harness.toml".into());
    if path == "doctor" {
        let config = args.next().unwrap_or_else(|| "harness.toml".into());
        anyhow::ensure!(args.next().is_none(), "Expected doctor [config]");
        return operations::doctor::run(&config).await;
    }
    if let Some(action) = args.next() {
        if action == "doctor" {
            anyhow::ensure!(args.next().is_none(), "Expected <config> doctor");
            return operations::doctor::run(&path).await;
        }
        if matches!(
            action.as_str(),
            "coordinator" | "gateway" | "presence" | "moderate"
        ) {
            return cluster::cli(&Config::load(&path)?, &action, args.collect()).await;
        }
        if action == "store" {
            return operations::store::cli(&path, args.collect()).await;
        }
        if action == "pack" {
            let config = Config::load(&path)?;
            let output = args.next().unwrap_or_else(|| "packs".to_owned());
            let plugins =
                extensions::Extensions::load(&config.extensions, config.addon_dir.as_deref())?;
            let pack = harness_assets::pack::build(&plugins.asset_roots())?;
            let path = pack.publish(std::path::Path::new(&output))?;
            println!("{}", serde_json::json!({"file": path, "pack":pack}));
            return Ok(());
        }
        if action == "import-velocity" {
            return operations::migration::cli(&path, args.collect());
        }
        if matches!(
            action.as_str(),
            "reload" | "history" | "trace" | "metrics" | "proxy-drain" | "proxy-reopen"
        ) {
            return operations::admin::cli(&path, &action, args.next()).await;
        }
        let mut config = Config::load(&path)?;
        // Backend administration only needs the control endpoints.
        config.extensions.clear();
        config.addon_dir = None;
        let network = Network::new(config)?;
        let id = args
            .next()
            .ok_or_else(|| anyhow::anyhow!("Expected a backend name"))?;
        return network.admin(&id, &action).await;
    }
    let config = Config::load(&path)?;
    let listener = TcpListener::bind(config.listen).await?;
    let admin_listen = config.admin_listen;
    let behind_gateway = config
        .cluster
        .as_ref()
        .is_some_and(|cluster| cluster.gateway.is_some());
    let runtime = Runtime::new(&path, config).await?;
    let (shutdown, stop) = watch::channel(false);
    let proxy = proxy::Proxy::new(runtime.clone(), stop)?;
    if let Some(address) = admin_listen {
        operations::admin::start(address, runtime.clone()).await?;
    }
    eprintln!("Harness listening on {}", listener.local_addr()?);
    let mut console = Box::pin(operations::console::run(runtime.clone()));
    let mut sessions = JoinSet::new();
    let mut limits = Limits::default();
    loop {
        tokio::select! {
            result = listener.accept() => {
                let (socket, peer) = result?;
                if sessions.len() >= 512 || (!behind_gateway && !limits.accept(peer.ip())) { continue; }
                let proxy = proxy.clone();
                sessions.spawn(async move {
                    if let Err(error) = proxy.connect(socket).await { eprintln!("{peer}: {error}"); }
                });
            }
            _ = sessions.join_next(), if !sessions.is_empty() => {}
            _ = &mut console => break,
            signal = tokio::signal::ctrl_c() => {
                signal?;
                break;
            }
        }
    }
    drop(listener);
    runtime
        .draining
        .store(true, std::sync::atomic::Ordering::Release);
    drop(console);
    shutdown.send_replace(true);
    runtime.web.stop().await;
    let _ = timeout(Duration::from_secs(5), async {
        while sessions.join_next().await.is_some() {}
    })
    .await;
    sessions.shutdown().await;
    Ok(())
}
