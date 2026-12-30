use crate::config::Config;
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::net::SocketAddr;
use toml::{Table, Value};

fn list(value: &Value) -> Result<Vec<String>> {
    let items = value.as_array().context("Expected a server list")?;
    ensure!(!items.is_empty(), "Empty server list");
    items
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_ascii_lowercase)
                .context("Invalid server name")
        })
        .collect()
}

fn preview(source: &Table, base: &Table) -> Result<(Table, serde_json::Value)> {
    let mut result = base.clone();
    let mut unsupported = BTreeSet::new();
    for key in source.keys() {
        if !matches!(
            key.as_str(),
            "servers"
                | "forced-hosts"
                | "online-mode"
                | "player-info-forwarding-mode"
                | "forwarding-secret-file"
                | "bind"
                | "config-version"
        ) {
            unsupported.insert(key.clone());
        }
    }
    let settings = source
        .get("servers")
        .and_then(Value::as_table)
        .context("Missing Velocity servers")?;
    let mut servers = Table::new();
    let mut addresses = BTreeMap::new();
    let template = base["servers"]
        .as_table()
        .context("Missing Harness servers")?;
    let mut missing = Vec::new();
    for (id, value) in settings {
        if id == "try" {
            continue;
        }
        let name = id.to_ascii_lowercase();
        let address: SocketAddr = value
            .as_str()
            .context("Expected a server address")?
            .parse()
            .context("Use numeric IP addresses and ports")?;
        ensure!(
            addresses.insert(name.clone(), address).is_none(),
            "Duplicate server name"
        );
        if let Some(existing) = template.get(&name) {
            let mut entry = existing
                .as_table()
                .context("Invalid server template")?
                .clone();
            entry.insert("address".into(), Value::String(address.to_string()));
            entry.remove("fallback");
            servers.insert(name, Value::Table(entry));
        } else {
            missing.push(name);
        }
    }
    let order = list(settings.get("try").context("Missing Velocity try order")?)?;
    let lobby = &order[0];
    let mut hosts = Table::new();
    let mut routes = Table::new();
    let mut host_lists = BTreeMap::new();
    if let Some(value) = source.get("forced-hosts") {
        for (index, (host, names)) in value
            .as_table()
            .context("Expected forced-hosts table")?
            .iter()
            .enumerate()
        {
            let names = list(names)?;
            let route = format!("velocity-{index}");
            let host = host.trim_end_matches('.').to_ascii_lowercase();
            hosts.insert(host.clone(), Value::String(route.clone()));
            routes.insert(route, Value::try_from(&names)?);
            host_lists.insert(host, names);
        }
    }
    for name in order.iter().chain(host_lists.values().flatten()) {
        ensure!(
            addresses.contains_key(name),
            "Unknown server in Velocity route"
        );
    }
    if let Some(entry) = servers.get_mut(lobby).and_then(Value::as_table_mut) {
        entry.insert("fallback".into(), Value::try_from(&order[1..])?);
    }
    result.insert("lobby".into(), Value::String(lobby.clone()));
    result.insert("servers".into(), Value::Table(servers));
    result.insert("hosts".into(), Value::Table(hosts));
    result.insert("ordered_routes".into(), Value::Table(routes));
    let mode = source
        .get("player-info-forwarding-mode")
        .and_then(Value::as_str)
        .unwrap_or("none");
    let mode = match mode.to_ascii_lowercase().as_str() {
        "none" => "none",
        "modern" => "modern",
        "legacy" => "legacy",
        "bungeeguard" => "bungeeguard",
        _ => "unknown",
    };
    let online = source
        .get("online-mode")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let bind = source
        .get("bind")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<SocketAddr>().ok());
    if let Some(address) = bind {
        result.insert("listen".into(), Value::String(address.to_string()));
    }
    if online {
        result.remove("offline_fixture");
    }
    if !online {
        unsupported.insert("offline authentication requires explicit loopback fixture".into());
    }
    if mode != "none" {
        unsupported.insert("Velocity forwarding replaced by Loom admissions".into());
    }
    let view = serde_json::json!({"servers":addresses,"try":order,"forced_hosts":host_lists,
        "online_mode":online,"bind":bind,"forwarding_mode":mode,"forwarding_secret_file":source.contains_key("forwarding-secret-file"),
        "missing_backend_settings":missing,"unsupported":unsupported});
    Ok((result, view))
}

pub fn cli(path: &str, args: Vec<String>) -> Result<()> {
    let (input, output) = match args.as_slice() {
        [input] => (input, None),
        [input, flag, output] if flag == "--activate" => (input, Some(output)),
        _ => bail!("Expected import-velocity velocity.toml [--activate output.toml]"),
    };
    let base = Config::load(path)?;
    let template = std::fs::read_to_string(path)?
        .parse::<Table>()
        .map_err(|_| anyhow::anyhow!("Invalid template"))?;
    let source = std::fs::read_to_string(input)?
        .parse::<Table>()
        .map_err(|_| anyhow::anyhow!("Invalid Velocity configuration"))?;
    let (result, view) = preview(&source, &template)?;
    println!("{}", serde_json::to_string_pretty(&view)?);
    if let Some(path) = output {
        ensure!(
            view["missing_backend_settings"]
                .as_array()
                .is_some_and(|v| v.is_empty()),
            "Add Loom control settings to the template first"
        );
        ensure!(
            view["online_mode"] == true || base.offline_fixture,
            "Offline mode requires explicit offline_fixture in the template"
        );
        let data = toml::to_string_pretty(&result)?;
        let config: Config =
            toml::from_str(&data).map_err(|_| anyhow::anyhow!("Invalid imported settings"))?;
        config.validate()?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        println!("Created {path}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_redacts_secrets_and_preserves_forced_order() {
        let template = crate::tests::FIXTURE.parse::<Table>().unwrap();
        let source = r#"
        online-mode=true
        player-info-forwarding-mode="modern"
        forwarding-secret-file="private-key"
        [servers]
        hub="127.0.0.1:25566"
        survival="127.0.0.1:25567"
        try=["survival","hub"]
        [forced-hosts]
        "PLAY.TEST"=["hub","survival"]
        "#
        .parse::<Table>()
        .unwrap();
        let (result, preview) = preview(&source, &template).unwrap();
        let view = preview.to_string();
        assert!(!view.contains("private-key") && !view.contains("aaaaaaaa"));
        let config: Config = result.try_into().unwrap();
        config.validate().unwrap();
        assert_eq!(config.lobby, "survival");
        assert_eq!(config.servers["survival"].fallback, ["hub"]);
        assert_eq!(
            config.ordered_routes[&config.hosts["play.test"]],
            ["hub", "survival"]
        );
    }
}
