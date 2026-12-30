use crate::protocol::packet::{Fields, handshake, string};
use crate::protocol::wire::Wire;
use crate::routing::control::Admission;
use anyhow::{Result, bail, ensure};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;
use tokio::net::TcpStream;
use uuid::Uuid;

#[derive(Debug)]
struct Rejected {
    forwarded: bool,
    missing_admission: bool,
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Backend refused login")
    }
}

impl std::error::Error for Rejected {}

pub(crate) async fn probe_paper_forwarding(server: &Server, boot: Uuid) -> Result<()> {
    let admission = Admission {
        boot,
        ticket: Uuid::new_v4(),
        session: Uuid::new_v4(),
        generation: 1,
        player: Uuid::new_v4(),
        name: "HarnessDoctor".into(),
        properties: Vec::new(),
        spawn: None,
        region: -1,
    };
    // Exercise the normal Velocity proof and expect the adapter to deny the unreserved ticket.
    let result = tokio::time::timeout(
        Duration::from_secs(4),
        login(server, &admission, Ipv4Addr::LOCALHOST.into(), None),
    )
    .await?;
    let Err(error) = result else {
        bail!("Paper accepted an unreserved diagnostic login");
    };
    let Some(rejection) = error
        .downcast_ref::<Rejected>()
        .filter(|reply| reply.forwarded)
    else {
        return Err(error.context("Paper forwarding negotiation failed"));
    };
    ensure!(
        rejection.missing_admission,
        "Paper did not acknowledge the forwarding proof and enforce the admission check"
    );
    Ok(())
}

fn missing_admission(fields: &mut Fields<'_>) -> Option<bool> {
    let message: serde_json::Value = serde_json::from_str(fields.string(8192).ok()?).ok()?;
    Some(
        message.as_str().or_else(|| message["text"].as_str())
            == Some("A valid Harness admission is required."),
    )
}

pub(super) async fn login(
    server: &Server,
    admission: &Admission,
    peer: IpAddr,
    mut client: Option<&mut Wire>,
) -> Result<(Wire, Vec<u8>)> {
    let mut wire = Wire::new(TcpStream::connect(server.address).await?)?;
    wire.send(&handshake("localhost", server.address.port()))
        .await?;
    let modern = server.adapter == Adapter::Paper;
    let mut forwarded = false;
    let mut hello = vec![0];
    string(&admission.name, &mut hello);
    let login_id = if modern {
        admission.player
    } else {
        admission.ticket
    };
    hello.extend_from_slice(login_id.as_bytes());
    wire.send(&hello).await?;
    loop {
        let packet = wire.read().await?;
        let mut fields = Fields::new(&packet);
        match fields.byte()? {
            0 => {
                return Err(Rejected {
                    forwarded,
                    missing_admission: forwarded
                        && missing_admission(&mut fields).unwrap_or_default(),
                }
                .into());
            }
            2 => {
                ensure!(
                    !modern || forwarded,
                    "Paper did not request authenticated forwarding"
                );
                ensure!(
                    fields.take(16)? == admission.player.as_bytes()
                        && fields.string(16)? == admission.name,
                    "Backend profile mismatch"
                );
                return Ok((wire, packet));
            }
            3 => {
                let threshold = fields.int()?;
                fields.finish()?;
                wire.compress(threshold);
            }
            4 => {
                let query_id = fields.int()?;
                if fields.string(128)? == forwarding::CHANNEL {
                    ensure!(
                        modern && !forwarded,
                        "Unexpected authenticated forwarding query"
                    );
                    let secret = server
                        .forwarding_secret
                        .as_deref()
                        .ok_or_else(|| anyhow::anyhow!("Missing forwarding secret"))?;
                    wire.send(&forwarding::response(
                        query_id,
                        fields.rest(),
                        secret,
                        admission,
                        peer,
                    )?)
                    .await?;
                    forwarded = true;
                    continue;
                }
                let Some(client) = client.as_deref_mut() else {
                    bail!("Destination requires login negotiation");
                };
                client.send(&packet).await?;
                let response = client.read().await?;
                let mut reply = Fields::new(&response);
                ensure!(
                    reply.byte()? == 2 && reply.int()? == query_id,
                    "Unexpected login query response"
                );
                wire.send(&response).await?;
            }
            _ => bail!("Unsupported backend login packet"),
        }
    }
}
use super::forwarding;
use crate::config::{Adapter, Server};
