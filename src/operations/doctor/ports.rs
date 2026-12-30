use crate::protocol::packet::{Fields, string, varint};
use crate::protocol::wire::Wire;
use anyhow::{Context, Result, ensure};
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;
use tokio::net::TcpStream;

const DEADLINE: Duration = Duration::from_secs(2);

pub(super) async fn tcp(address: SocketAddr) -> Result<()> {
    connect(address).await.map(drop)
}

async fn connect(address: SocketAddr) -> Result<TcpStream> {
    Ok(tokio::time::timeout(DEADLINE, TcpStream::connect(address))
        .await
        .with_context(|| format!("Timed out connecting to {address}"))??)
}

pub(super) fn available(address: SocketAddr) -> bool {
    std::net::TcpListener::bind(address).is_ok()
}

pub(super) fn executable_exists(path: &Path) -> bool {
    if path.is_absolute() {
        return path.is_file();
    }
    std::env::var_os("PATH").is_some_and(|search| {
        std::env::split_paths(&search).any(|dir| {
            let file = dir.join(path);
            file.is_file()
                || (cfg!(windows)
                    && path.extension().is_none()
                    && file.with_extension("exe").is_file())
        })
    })
}

pub(super) async fn entry(address: SocketAddr, versions: Vec<usize>) -> Result<String> {
    let address = if address.ip().is_unspecified() {
        if address.is_ipv4() {
            SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), address.port())
        } else {
            SocketAddr::new(std::net::Ipv6Addr::LOCALHOST.into(), address.port())
        }
    } else {
        address
    };
    for version in &versions {
        tokio::time::timeout(DEADLINE, ping(address, *version))
            .await
            .with_context(|| format!("Status timeout at {address} for protocol {version}"))??;
    }
    let versions: Vec<_> = versions.iter().map(usize::to_string).collect();
    Ok(format!(
        "{address}, verified protocol status for {}",
        versions.join(", ")
    ))
}

async fn ping(address: SocketAddr, version: usize) -> Result<()> {
    let mut wire = Wire::new(connect(address).await?)?;
    let mut handshake = vec![0];
    varint(version, &mut handshake);
    string(&address.ip().to_string(), &mut handshake);
    handshake.extend(address.port().to_be_bytes());
    handshake.push(1);
    wire.send(&handshake).await?;
    wire.send(&[0]).await?;
    let packet = wire.read().await?;
    let mut fields = Fields::new(&packet);
    ensure!(
        fields.int()? == 0,
        "Unexpected status packet from {address}"
    );
    let status: serde_json::Value = serde_json::from_str(fields.string(16384)?)?;
    fields.finish()?;
    ensure!(
        status["version"]["protocol"].as_u64() == Some(version as u64),
        "Listener {address} did not advertise protocol {version}"
    );
    ensure!(
        status["description"]["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("Harness | ")),
        "Listener {address} did not identify itself as Harness"
    );
    let ping = [1, 8, 6, 7, 5, 3, 0, 9, 0];
    wire.send(&ping).await?;
    ensure!(
        wire.read().await? == ping,
        "Listener {address} did not echo its status ping"
    );
    Ok(())
}

pub(super) async fn administration(address: SocketAddr) -> Result<String> {
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(DEADLINE)
        .build()?;
    let status = http
        .get(format!("http://{address}/proxy-status"))
        .bearer_auth(super::super::admin::token()?)
        .send()
        .await?
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    ensure!(
        status["accepting"].is_boolean(),
        "Invalid readiness response"
    );
    Ok(format!(
        "{address}, accepting {}, authenticated forwarding {}",
        status["accepting"], status["forwarded_address"]
    ))
}
