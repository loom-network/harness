use super::session::Session;
use anyhow::Result;
use harness_extension_api::Event;
use harness_protocol::packet::{Fields, command};

impl Session {
    pub(super) async fn intercept(&mut self, packet: &[u8]) -> Result<bool> {
        let (event, text) = if packet[0] == 6 {
            (Event::Chat, Fields::new(&packet[1..]).string(1024)?)
        } else if let Some(line) = command(packet)? {
            (Event::CommandInput, line)
        } else {
            return Ok(false);
        };
        let output = self
            .network
            .event(&self.player, event, &self.backend.id, text)
            .await;
        let cancelled = output.deny.is_some();
        self.apply(output).await?;
        Ok(cancelled)
    }

    pub(super) async fn transfer_failed(&mut self, destination: &str, error: &str) -> Result<()> {
        let mut input = self.network.snapshot(
            &self.player,
            Event::TransferFailed,
            &self.backend.id,
            destination,
        );
        input.arguments = serde_json::json!({"target":destination,"reason":error,
            "transfer":self.network.telemetry.last_transfer(input.player)});
        let output = self.network.extensions.dispatch(input).await;
        self.apply(output).await
    }

    pub(super) async fn health_events(&mut self) -> Result<()> {
        if !self.network.extensions.needs_directory() {
            return Ok(());
        }
        for id in self
            .network
            .config
            .servers
            .keys()
            .cloned()
            .collect::<Vec<_>>()
        {
            let status = self
                .network
                .sample(&id)
                .map(|(health, _)| {
                    (
                        health.ready && !health.draining,
                        health.players,
                        health.reserved,
                        health.capacity,
                    )
                })
                .unwrap_or_default();
            let old = self.ui.health.insert(id.clone(), status);
            if old.is_none_or(|previous| previous == status) {
                continue;
            }
            let mut input =
                self.network
                    .snapshot(&self.player, Event::ServerChanged, &self.backend.id, &id);
            input.arguments = serde_json::json!({"ready":status.0,"players":status.1,"reserved":status.2,"capacity":status.3});
            let output = self.network.extensions.dispatch(input).await;
            self.apply(output).await?;
        }
        Ok(())
    }
}
