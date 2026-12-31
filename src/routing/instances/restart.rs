use super::{Health, Network, available};
use anyhow::{Context, Result, ensure};
use std::time::Duration;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

impl Network {
    pub(crate) fn owns_instance(&self, health: &Health) -> bool {
        self.cluster.is_none()
            && self.config.servers[&health.id].on_demand.is_some()
            && self
                .instances
                .slot(&health.id)
                .try_lock()
                .is_ok_and(|p| p.owns_boot(health.boot))
    }

    pub(crate) async fn restart_instance(&self, id: &str, boot: Uuid) -> Result<Duration> {
        ensure!(
            self.cluster.is_none(),
            "Managed restart is available on a single proxy."
        );
        let server = self.config.servers.get(id).context("Unknown server.")?;
        let settings = server
            .on_demand
            .as_ref()
            .context("Restart this server from its console.")?;
        let slot = self.instances.slot(id);
        let mut process = slot
            .try_lock()
            .context("Loom is finishing another lifecycle operation. Try again shortly.")?;
        let health = self
            .health(id)
            .await
            .context("Could not verify the server’s status.")?;
        ensure!(
            health.boot == boot,
            "The server restarted. Review its current status."
        );
        ensure!(
            health.ready && health.draining && health.players == 0 && health.reserved == 0,
            "Loom must be ready, drained, and free of players and reservations."
        );
        self.record(health);
        process.restart(settings, boot).await?;
        Ok(settings.startup_timeout())
    }

    pub(crate) async fn wait_for_restart(
        &self,
        id: &str,
        previous: Uuid,
        startup: Duration,
    ) -> Result<Health> {
        let server = &self.config.servers[id];
        let settings = server.on_demand.as_ref().expect("managed server");
        timeout(startup, async {
            loop {
                let health = self
                    .health(id)
                    .await
                    .ok()
                    .filter(|health| health.boot != previous);
                let slot = self.instances.slot(id);
                let mut process = slot.lock().await;
                let exited = process.observe(settings, health.as_ref(), || {
                    available(server.address, server.control)
                })?;
                ensure!(
                    exited.is_none() && process.launched().is_some(),
                    "Loom exited during startup."
                );
                if let Some(health) = health.filter(|health| process.owns_boot(health.boot)) {
                    self.record(health.clone());
                    if health.ready && !health.draining {
                        return Ok(health);
                    }
                }
                drop(process);
                sleep(Duration::from_millis(500)).await;
            }
        })
        .await
        .context("Loom did not become ready within its configured startup window.")?
    }
}
