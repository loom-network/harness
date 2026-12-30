use crate::routing::runtime::Runtime;
use anyhow::{Result, bail};
use std::io::{self, BufRead, IsTerminal, Write};
use tokio::sync::mpsc;
use uuid::Uuid;

const HELP: &str = "help | reload | list | addons | inspect | status [server] | drain <server> | \
reopen <server> | proxy-drain | proxy-reopen | history <name or UUID> | trace <UUID> | metrics | stop";

// Blocking terminal input must never occupy a Tokio worker or delay a shutdown.
fn input() -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel(8);
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let interactive = stdin.is_terminal();
        let mut lines = stdin.lock().lines();
        loop {
            if interactive {
                print!("harness> ");
                let _ = io::stdout().flush();
            }
            let Some(Ok(line)) = lines.next() else { break };
            if sender.blocking_send(line).is_err() {
                break;
            }
        }
    });
    receiver
}

pub async fn run(runtime: Runtime) {
    let mut lines = input();
    if io::stdin().is_terminal() {
        println!("Type help for console commands.");
    }
    while let Some(line) = lines.recv().await {
        let words: Vec<_> = line
            .trim()
            .trim_start_matches('/')
            .split_whitespace()
            .collect();
        match execute(&runtime, &words).await {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => eprintln!("Console: {error}"),
        }
    }
    // A detached proxy or a service can have closed standard input.
    std::future::pending::<()>().await;
}

async fn execute(runtime: &Runtime, words: &[&str]) -> Result<bool> {
    let network = runtime.snapshot();
    match words {
        [] => {}
        ["help"] => println!("{HELP}"),
        ["stop" | "shutdown"] => {
            println!("Stopping Harness...");
            return Ok(true);
        }
        ["reload"] => match runtime.reload().await {
            Ok(revision) => {
                let current = runtime.snapshot();
                println!("Reloaded config and addons. Revision {revision}.");
                println!(
                    "Addons: {}",
                    current.extensions.names().collect::<Vec<_>>().join(", ")
                );
            }
            Err(error) => bail!("Reload rejected: {error}. Previous revision remains active."),
        },
        ["list" | "players"] => {
            let sessions = network.telemetry.sessions();
            println!("{} online", sessions.len());
            for session in sessions {
                println!(
                    "{} ({}) on {}",
                    session.name, session.player, session.server
                );
            }
        }
        ["inspect"] => {
            for line in network.extensions.inspect() {
                println!("{line}");
            }
        }
        ["addons" | "plugins"] => {
            println!(
                "Loaded addons: {}",
                network.extensions.names().collect::<Vec<_>>().join(", ")
            );
        }
        ["status" | "servers"] => {
            println!(
                "Revision {}. Lobby: {}",
                network.revision, network.config.lobby
            );
            for id in network.config.servers.keys() {
                if let Some((health, _)) = network.sample(id) {
                    println!(
                        "{id}: ready={} draining={} players={}/{} reserved={} TPS={:.1}",
                        health.ready,
                        health.draining,
                        health.players,
                        health.capacity,
                        health.reserved,
                        health.tps
                    );
                } else {
                    println!("{id}: waiting for health");
                }
            }
        }
        ["status", id] => network.admin(id, "status").await?,
        [action @ ("drain" | "reopen"), id] => {
            let health = runtime.set_drain(id, action, false).await?;
            crate::routing::server_control::print_health(&health)?;
        }
        [action @ ("proxy-drain" | "proxy-reopen")] => {
            let drain = *action == "proxy-drain";
            runtime
                .draining
                .store(drain, std::sync::atomic::Ordering::Release);
            println!("Proxy draining: {drain}");
        }
        ["history", player] => {
            let id = player
                .parse::<Uuid>()
                .ok()
                .or_else(|| {
                    network
                        .telemetry
                        .players()
                        .into_iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(player))
                        .map(|(_, id)| id)
                })
                .ok_or_else(|| anyhow::anyhow!("Expected an online player or UUID"))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&network.telemetry.history(id))?
            );
        }
        ["trace", id] => {
            let record = network
                .telemetry
                .trace(id.parse()?)
                .ok_or_else(|| anyhow::anyhow!("Trace not found on this proxy"))?;
            println!("{}", serde_json::to_string_pretty(record.as_ref())?);
        }
        ["metrics"] => print!("{}", super::metrics::render(&network)),
        _ => bail!("Unknown command or arguments. Type help."),
    }
    Ok(false)
}
