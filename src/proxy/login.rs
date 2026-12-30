use super::{Network, Player, Proxy, SessionGuard, Wire, backend};
use crate::operations::telemetry::Trace;
use crate::protocol::auth::apply_compression;
use crate::protocol::client::ClientProtocol;
use anyhow::{Context, Result, ensure};
use harness_extension_api::Event;

pub(super) fn rejection(network: &Network, key: &str, trace: uuid::Uuid) -> Vec<u8> {
    let lang = &network.config.lang;
    let reference = lang.raw(None, "login.reference", &[("trace", &trace.to_string())]);
    super::text(0, &format!("{}\n{reference}", lang.plain(key)))
}

impl Proxy {
    pub(super) async fn login(
        &self,
        (wire, protocol, address): (&mut Wire, ClientProtocol, std::net::IpAddr),
        host: &str,
        network: &Network,
        trace: &mut Trace,
        guard: &mut Option<SessionGuard>,
    ) -> Result<(Player, backend::Prepared)> {
        let profile = self
            .auth
            .login(wire, network.config.offline_fixture, protocol.version())
            .await?;
        trace.player(profile.player);
        ensure!(
            self.active.lock().unwrap().insert(profile.player),
            "Duplicate session"
        );
        let guard = guard.insert(SessionGuard {
            cluster: None,
            active: self.active.clone(),
            player: profile.player,
            telemetry: network.telemetry.clone(),
            pending_login: None,
        });
        let mut player = Player::new(profile, address);
        let mut recovered = None;
        if let Some(cluster) = &network.cluster {
            let id = cluster.identity(player.profile.player, player.session);
            let reply = cluster
                .call(harness_coordination::Request::Claim {
                    id,
                    name: player.profile.name.clone(),
                })
                .await?;
            guard.cluster = Some((cluster.clone(), id));
            player.muted = reply.muted;
            player.waiting = reply.waiting;
            recovered = reply.destination;
        }
        guard.pending_login = Some((network.clone(), player.clone()));
        let output = network.event(&player, Event::Login, "", host).await;
        if let Some(reason) = output.deny {
            anyhow::bail!("{reason}");
        }
        let unfinished = network
            .recover_join(player.profile.player, player.session, trace)
            .await
            .context("The previous transfer is still being recovered")?;
        let target = unfinished
            .as_deref()
            .or(output.route.as_deref())
            .or(recovered.as_deref())
            .unwrap_or_else(|| network.route(host));
        let prepared = network
            .prepare(
                &mut player,
                target,
                None,
                unfinished.is_none(),
                Some(wire),
                trace,
            )
            .await?;
        network.track_commit(&prepared.admission).await?;
        wire.send(&[3, 128, 2]).await?;
        if protocol.version() >= 778 {
            apply_compression(wire).await?;
        }
        wire.compress(256);
        protocol.login_success(wire, &prepared.success).await?;
        Ok((player, prepared))
    }
}
