mod ports;

use crate::config::{Adapter, Config};
use crate::routing::control::Network;
use anyhow::{Context, Result, ensure};
use harness_coordination::Request;
use std::net::SocketAddr;
use tokio::task::JoinSet;

type Check = (&'static str, String);

pub(crate) async fn run(path: &str) -> Result<()> {
    let mut config = Config::load(path)?;
    println!("OK configuration {path}");
    let cluster = config.cluster.take();
    let admin = config.admin_listen;
    let entry = cluster
        .as_ref()
        .and_then(|settings| settings.gateway.as_ref());
    let address = entry.map_or(config.listen, |gateway| gateway.listen);
    let mut versions = vec![767];
    versions.extend(&config.experimental_protocols);
    versions.sort_unstable();
    versions.dedup();
    config.extensions.clear();
    config.addon_dir = None;
    let network = Network::new(config)?;
    let mut checks = JoinSet::new();
    if entry.is_some() {
        let game = network.config.listen;
        checks.spawn(async move {
            named(
                "proxy listener",
                ports::tcp(game).await.map(|()| game.to_string()),
            )
        });
    }
    checks.spawn(async move { named("Minecraft entry", ports::entry(address, versions).await) });
    if let Some(address) = admin {
        checks.spawn(
            async move { named("proxy administration", ports::administration(address).await) },
        );
    }
    if cluster.is_some() {
        checks.spawn(async move { named("coordinator", coordinator(cluster).await) });
    }
    for id in network.config.servers.keys() {
        let id = id.clone();
        let network = network.clone();
        checks.spawn(async move {
            let result = backend(&network, &id).await;
            named(&format!("backend {id}"), result)
        });
    }
    let mut results = Vec::new();
    while let Some(check) = checks.join_next().await {
        results.push(check?);
    }
    results.sort_unstable_by(|(_, first), (_, second)| first.cmp(second));
    let failures = results
        .iter()
        .filter(|(status, _)| *status == "FAIL")
        .count();
    for (status, message) in results {
        println!("{status} {message}");
    }
    ensure!(failures == 0, "{failures} Harness diagnostics failed");
    Ok(())
}

fn named(name: &str, result: Result<String>) -> Check {
    match result {
        Ok(message) => ("OK", format!("{name}: {message}")),
        Err(error) => ("FAIL", format!("{name}: {error:#}")),
    }
}

async fn backend(network: &Network, id: &str) -> Result<String> {
    let server = &network.config.servers[id];
    let (control, game) = tokio::join!(network.health(id), ports::tcp(server.address));
    if let Some(settings) = &server.on_demand
        && control.as_ref().err().is_some_and(|error| {
            error
                .downcast_ref::<reqwest::Error>()
                .is_some_and(reqwest::Error::is_connect)
        })
        && ports::available(server.address)
        && ports::available(server.control)
    {
        ensure!(settings.directory.is_dir(), "Missing on-demand directory");
        ensure!(
            ports::executable_exists(&settings.executable),
            "On-demand executable is missing"
        );
        return Ok("cold on-demand instance, game and control ports available".to_owned());
    }
    let health = control.context("Authenticated control health check failed")?;
    game.context("Game port is unavailable")?;
    let forwarding = if server.adapter == Adapter::Paper {
        crate::routing::backend::probe_paper_forwarding(server, health.boot).await?;
        "verified Velocity forwarding and admission rejection"
    } else {
        "authenticated admission tickets"
    };
    let mode = if health.draining {
        "draining"
    } else if health.ready {
        "ready"
    } else {
        "warming"
    };
    Ok(format!(
        "{mode}, protocol {}, {forwarding}; capabilities {}",
        health.protocol,
        health.capabilities.join(", ")
    ))
}

async fn coordinator(config: Option<crate::cluster::Config>) -> Result<String> {
    let address: SocketAddr = config
        .as_ref()
        .context("Missing coordinator configuration")?
        .address;
    let cluster =
        crate::cluster::Cluster::new(&config)?.context("Missing coordinator configuration")?;
    let (_, result) = tokio::try_join!(cluster.call(Request::Probe), cluster.call(Request::List))?;
    Ok(format!("{address}, {} active leases", result.online.len()))
}
