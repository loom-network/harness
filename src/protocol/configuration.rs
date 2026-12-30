use crate::protocol::client::ClientLink;
use crate::protocol::packet::{Fields, disconnect, string};
use crate::protocol::wire::Link;
use crate::routing::backend::{Player, Prepared};
use anyhow::{Context, Result, bail, ensure};
use harness_protocol::translation::Phase;
use std::time::Duration;
use tokio::time::timeout;

pub struct Backend {
    pub id: String,
    pub entity: u32,
    pub capabilities: Vec<String>,
    pub admission: crate::routing::control::Admission,
    pub link: Link,
}

pub fn channels(player: &mut Player, packet: &[u8]) -> Result<()> {
    let mut fields = Fields::new(&packet[1..]);
    let channel = fields.string(256)?;
    if matches!(channel, "minecraft:register" | "minecraft:unregister") {
        let names = std::str::from_utf8(fields.rest())?.split('\0');
        for name in names {
            ensure!(
                name.len() <= 256 && player.channels.len() < 1024,
                "Too many channels"
            );
            if channel == "minecraft:register" {
                player.channels.insert(name.to_owned());
            } else {
                player.channels.remove(name);
            }
        }
    }
    Ok(())
}

async fn replay_channels(player: &Player, backend: &mut Backend) -> Result<()> {
    if !player.channels.is_empty() {
        let mut packet = vec![2];
        string("minecraft:register", &mut packet);
        let names: Vec<_> = player.channels.iter().map(String::as_str).collect();
        packet.extend_from_slice(names.join("\0").as_bytes());
        backend.link.send(&packet).await?;
    }
    Ok(())
}

pub async fn configure(
    client: &mut ClientLink,
    player: &mut Player,
    prepared: Prepared,
    switching: bool,
) -> Result<Backend> {
    let mut backend = Backend {
        id: prepared.id,
        entity: 0,
        admission: prepared.admission,
        capabilities: prepared.capabilities,
        link: prepared.wire.into_link(),
    };
    if switching {
        // Close the old resource-pack stack before the new configuration exchange.
        if !prepared.staged_pack {
            client.send(&[0x45, 0]).await?;
        }
        client.send(&[0x69]).await?;
        loop {
            let packet = client.read_game().await?;
            if packet == [0x0c] {
                break;
            }
        }
    } else {
        ensure!(
            client.read_game().await? == [3],
            "Expected login acknowledgement"
        );
    }
    client.set_phase(Phase::Configuration);
    backend.link.send(&[3]).await?;
    if switching {
        replay_channels(player, &mut backend).await?;
    }
    let mut finished = false;
    loop {
        tokio::select! {
            data = client.read_game() => {
                let packet = data?;
                if packet[0] == 0 {
                    player.update_settings(&packet)?;
                }
                if packet[0] == 2 { channels(player, &packet)?; }
                if packet[0] == 3 {
                    ensure!(finished && packet.len() == 1, "Early configuration acknowledgement");
                    backend.link.send(&packet).await?;
                    break;
                }
                backend.link.send(&packet).await?;
            }
            data = backend.link.read() => {
                let packet = data?;
                if prepared.staged_pack && packet[0] == 9
                    && let Some(pack) = &prepared.required_pack
                    && packet.get(1..17) == Some(pack.id.as_bytes().as_slice())
                {
                    let mut loaded = vec![6];
                    loaded.extend_from_slice(pack.id.as_bytes());
                    loaded.push(0);
                    backend.link.send(&loaded).await?;
                    continue;
                }
                if packet[0] == 2 {
                    client.send(&packet).await?;
                    bail!("Backend rejected configuration");
                }
                if packet[0] == 3 {
                    if let Some(channel) = prepared.required_channels.iter().find(|c| !player.channels.contains(*c)) {
                        let reason = prepared.lang.raw(player.locale.as_deref(), "login.channel", &[("server", &backend.id), ("channel", channel)]);
                        client.send(&disconnect(2, &reason)).await?;
                        bail!("{reason}");
                    }
                    finished = true;
                }
                client.send(&packet).await?;
            }
        }
    }
    client.set_phase(Phase::Play);
    let packet = timeout(Duration::from_secs(10), backend.link.read()).await??;
    if packet[0] == 0x1d {
        client.send(&packet).await?;
        bail!("Backend refused world entry");
    }
    ensure!(packet[0] == 0x2b, "Expected play login");
    backend.entity = u32::from_be_bytes(packet.get(1..5).context("Missing entity ID")?.try_into()?);
    client.send(&packet).await?;

    Ok(backend)
}
