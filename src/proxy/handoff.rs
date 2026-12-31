use super::session::Session;
use crate::operations::telemetry::Trace;
use crate::protocol::{configuration::configure, packet::disconnect};
use crate::routing::backend::Prepared;
use anyhow::{Result, bail};
use harness_extension_api::{Event, Tone};
use std::time::{Duration, Instant};
use tokio::time::timeout;

impl Session {
    pub(super) async fn redirect(&mut self, address: std::net::SocketAddr) -> Result<()> {
        use crate::protocol::packet::{string, varint};
        self.network
            .release(&self.backend.id, &self.backend.admission)
            .await?;
        if let Some(cluster) = &self.network.cluster {
            let id = cluster.identity(self.player.profile.player, self.player.session);
            cluster
                .call(harness_coordination::Request::Release { id })
                .await?;
        }
        let mut packet = vec![0x73];
        string(&address.ip().to_string(), &mut packet);
        varint(address.port() as usize, &mut packet);
        self.client.send(&packet).await
    }

    pub(super) fn trace(&self, kind: &'static str) -> Trace {
        let mut trace = self
            .network
            .telemetry
            .begin(self.network.revision, kind, &self.backend.id);
        trace.player(self.player.profile.player);
        trace.protocol(self.client.protocol());
        trace
    }

    pub(super) async fn switch(&mut self, target: &str, fallback: bool) -> Result<()> {
        if !fallback && !self.waiting_for(target) {
            self.clear_waiting().await?;
        }
        self.switch_to(target, fallback, None).await
    }

    async fn switch_to(
        &mut self,
        target: &str,
        fallback: bool,
        boot: Option<uuid::Uuid>,
    ) -> Result<()> {
        let output = self
            .network
            .event(&self.player, Event::Switch, &self.backend.id, target)
            .await;
        if let Some(reason) = output.deny {
            let mut trace = self.trace("switch");
            let reference = trace.id();
            trace.route(target);
            trace.finish(false, &reason);
            self.feedback(Tone::Warning, harness_ui::Text::Plain(reason))
                .await?;
            return self.routing_reference(reference).await;
        }
        let target = output.route.as_deref().unwrap_or(target);
        let can_wait = !fallback && boot.is_none();
        if can_wait && !self.enter_managed_queue(target).await? {
            return Ok(());
        }
        self.switch_ready(target, fallback, boot, can_wait).await
    }

    pub(super) async fn switch_ready(
        &mut self,
        target: &str,
        fallback: bool,
        boot: Option<uuid::Uuid>,
        can_wait: bool,
    ) -> Result<()> {
        if self.network.sample(target).is_none()
            && self.network.config.servers.contains_key(target)
            && let Ok(fresh) = self.network.health(target).await
        {
            self.network.record(fresh);
        }
        let mut trace = self.trace(if fallback { "maintenance" } else { "switch" });
        self.notify(Tone::Progress, "travel.preparing", &[("server", target)])
            .await?;
        let result = self.prepare_switch(target, fallback, &mut trace).await;
        let result = match result {
            Ok(prepared) if boot.is_some_and(|id| id != prepared.admission.boot) => {
                self.network
                    .cancel_prepare(&prepared.id, &prepared.admission)
                    .await?;
                Err(anyhow::anyhow!("The batch destination restarted"))
            }
            other => other,
        };
        match result {
            Ok(prepared) => Box::pin(self.transfer(prepared, false, trace)).await,
            Err(error) => {
                let reference = trace.id();
                trace.finish(false, &error.to_string());
                self.transfer_failed(target, &error.to_string()).await?;
                if (can_wait || self.waiting_for(target))
                    && error.is::<crate::routing::instances::Warming>()
                {
                    self.wait_for_route(target);
                    self.notify(Tone::Progress, "travel.warming", &[("server", target)])
                        .await
                } else if self.queued_for(target)
                    && error.to_string() == "No eligible server available"
                {
                    self.notify_waiting_position().await
                } else if fallback {
                    self.notify(Tone::Progress, "travel.maintenance", &[]).await
                } else {
                    if self.waiting_for(target) {
                        self.clear_waiting().await?;
                    }
                    self.notify(
                        Tone::Warning,
                        "travel.failed",
                        &[("server", target), ("current", &self.backend.id.clone())],
                    )
                    .await?;
                    self.routing_reference(reference).await
                }
            }
        }
    }

    pub(super) async fn prepare_switch(
        &mut self,
        target: &str,
        fallback: bool,
        trace: &mut Trace,
    ) -> Result<Prepared> {
        trace.route(target);
        if self
            .backend
            .capabilities
            .iter()
            .any(|capability| capability == "handoff_checkpoint")
        {
            trace.stage("source checkpoint");
            self.network
                .source_action(&self.backend.id, "/checkpoint", &self.backend.admission)
                .await?;
        }
        self.network
            .prepare(
                &mut self.player,
                target,
                Some(&self.backend.id),
                fallback,
                None,
                trace,
            )
            .await
    }

    pub(super) async fn maintenance_move(&mut self) -> Result<()> {
        use crate::routing::maintenance::Move;
        match self
            .runtime
            .claim_maintenance(&self.backend.id, &self.backend.admission)
        {
            None | Some(Move::Hold) => Ok(()),
            Some(Move::Target(transfer)) => {
                self.switch_to(&transfer.target.name, false, Some(transfer.target.boot))
                    .await
            }
            Some(Move::Automatic) => {
                let target = self
                    .network
                    .config
                    .maintenance
                    .as_ref()
                    .unwrap_or(&self.network.config.lobby)
                    .clone();
                self.switch(&target, true).await
            }
        }
    }

    pub(super) async fn recover(&mut self, lost: bool) -> Result<()> {
        self.recover_on_reconnect |= lost;
        self.refresh();
        let mut trace = self.trace("recovery");
        let target = self.backend.id.clone();
        let result = self
            .network
            .prepare(
                &mut self.player,
                &target,
                Some(&self.backend.id),
                true,
                None,
                &mut trace,
            )
            .await;
        let result = match result {
            Err(_) if self.network.config.lobby != target => {
                self.network
                    .prepare(
                        &mut self.player,
                        &self.network.config.lobby,
                        Some(&target),
                        true,
                        None,
                        &mut trace,
                    )
                    .await
            }
            result => result,
        };
        match result {
            Ok(prepared) => Box::pin(self.transfer(prepared, lost, trace)).await,
            Err(_) => {
                let reference = trace.id();
                trace.finish(false, "No fallback available");
                let lang = &self.network.config.lang;
                let packet = disconnect(
                    0x1d,
                    &format!(
                        "{}\n{}",
                        lang.raw(self.player.locale.as_deref(), "login.recovery", &[]),
                        lang.raw(
                            self.player.locale.as_deref(),
                            "login.reference",
                            &[("trace", &reference.to_string())]
                        ),
                    ),
                );
                self.client.send(&packet).await?;
                bail!("No fallback available")
            }
        }
    }

    pub(super) async fn transfer(
        &mut self,
        prepared: Prepared,
        lost: bool,
        mut trace: Trace,
    ) -> Result<()> {
        let id = prepared.id.clone();
        let admission = prepared.admission.clone();
        let result = timeout(Duration::from_secs(15), async {
            self.suspend_ui().await?;
            self.recover_on_reconnect = true;
            if !lost {
                trace.stage("source release");
                self.network
                    .release(&self.backend.id, &self.backend.admission)
                    .await?;
            }
            trace.stage("ownership decision");
            self.network.track_commit(&prepared.admission).await?;
            trace.stage("configuration");
            let previous = self.backend.id.clone();
            self.backend = configure(&mut self.client, &mut self.player, prepared, true).await?;
            self.recover_on_reconnect = false;
            self.player.previous_server = Some(previous);
            self.backend_tree = None;
            self.suggestions.clear();
            self.last_move = Instant::now();
            Ok::<_, anyhow::Error>(())
        })
        .await;
        if !matches!(result, Ok(Ok(()))) {
            trace.finish(false, "Handoff failed or timed out");
            self.network.cancel_prepare(&id, &admission).await?;
        } else {
            trace.finish(true, "");
            self.record_local_wait(&id);
            if let Err(error) = self.clear_waiting().await {
                eprintln!(
                    "Could not complete queue entry for {}: {error:#}",
                    self.player.profile.name
                );
            }
            self.network.telemetry.connect(&self.player, &self.backend);
            self.network.refresh_permissions(&self.backend).await;
            self.ui.permissions = self.network.permissions(self.player.profile.player, &id);
            let output = self
                .network
                .event(&self.player, Event::Switched, &id, "")
                .await;

            self.notify(Tone::Success, "travel.connected", &[("server", &id)])
                .await?;
            self.restore_ui_packs().await?;
            self.resume_ui().await?;
            self.apply(output).await?;
        }
        result?
    }
}
