use super::session::Session;
use crate::protocol::packet::disconnect;
use anyhow::Result;
use std::time::{Duration, Instant};

impl Session {
    pub(super) async fn check(&mut self) -> Result<()> {
        let previous = self.network.revision;

        self.refresh();
        if self
            .runtime
            .draining
            .load(std::sync::atomic::Ordering::Acquire)
            && self.runtime.replacement_ready()
            && let Some(replacement) = self
                .network
                .config
                .cluster
                .as_ref()
                .and_then(|config| config.replacement)
        {
            self.network
                .event(
                    &self.player,
                    harness_extension_api::Event::Disconnect,
                    &self.backend.id,
                    "",
                )
                .await;
            self.redirect(replacement).await?;
            anyhow::bail!("Transferred to another proxy");
        }
        if let Some(cluster) = &self.network.cluster {
            let id = cluster.identity(self.player.profile.player, self.player.session);
            match cluster
                .call(harness_coordination::Request::Heartbeat {
                    id,
                    server: self.backend.id.clone(),
                })
                .await
            {
                Ok(reply) => {
                    self.player.muted = reply.muted;
                    self.update_waiting(reply.waiting).await?;
                    self.receive_relay(reply.notices).await?;
                }
                Err(error) => {
                    self.client
                        .send(&disconnect(
                            0x1d,
                            &self.network.config.lang.raw(
                                self.player.locale.as_deref(),
                                "login.closed",
                                &[],
                            ),
                        ))
                        .await?;
                    return Err(error);
                }
            }
        }
        self.network.refresh_permissions(&self.backend).await;
        let permissions = self
            .network
            .permissions(self.player.profile.player, &self.backend.id);
        let changed = self.ui.permissions != permissions;
        self.ui.permissions = permissions;
        if (previous != self.network.revision || changed)
            && let Some(packet) = self.backend_tree.as_ref()
        {
            let updated = harness_commands::merge(
                packet,
                &self.network.commands,
                &self.network.context(self.player.profile.player),
            )?;
            self.client.send(&updated).await?;
        }
        if previous != self.network.revision {
            self.ui.timers.clear();
            self.clear_ui_packs().await?;
            self.reset_ui().await?;
            let joined = self
                .network
                .event(
                    &self.player,
                    harness_extension_api::Event::Joined,
                    &self.backend.id,
                    "",
                )
                .await;
            self.apply(joined).await?;
        }
        if changed {
            let output = self
                .network
                .event(
                    &self.player,
                    harness_extension_api::Event::PermissionsChanged,
                    &self.backend.id,
                    "",
                )
                .await;
            self.apply(output).await?;
        }
        self.health_events().await?;
        self.check_form().await?;
        self.plugin_tick().await?;
        // An overloaded server can miss control polls while its play socket is live.
        // New admissions still require a fresh sample.
        let Some((health, _)) = self
            .network
            .sample_with_age(&self.backend.id, Duration::from_secs(15))
        else {
            return self.recover(false).await;
        };
        if health.boot != self.backend.admission.boot {
            return self.recover(true).await;
        }
        if health.draining && self.last_move.elapsed() > Duration::from_secs(5) {
            let Ok(_permit) = self.network.evacuations.clone().try_acquire_owned() else {
                return Ok(());
            };
            self.last_move = Instant::now();
            self.maintenance_move().await?;
        }
        self.poll_waiting_route().await
    }
}
