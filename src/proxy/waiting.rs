use super::session::Session;
use anyhow::Result;
use harness_extension_api::Tone;
use std::time::{Duration, Instant};

pub(super) struct WaitingRoute {
    target: String,
    started: Instant,
    timeout: Duration,
}

impl Session {
    pub(super) fn wait_for_route(&mut self, target: &str) {
        self.waiting = Some(WaitingRoute {
            target: target.into(),
            started: Instant::now(),
            timeout: self.network.startup_window(target),
        });
    }

    pub(super) async fn poll_waiting_route(&mut self) -> Result<()> {
        let Some(waiting) = &self.waiting else {
            return Ok(());
        };
        if !self
            .network
            .candidates(
                &waiting.target,
                self.player.profile.player,
                Some(&self.backend.id),
                false,
            )
            .is_empty()
        {
            let route = self.waiting.take().unwrap();
            return self.switch_ready(&route.target, false, None, false).await;
        }
        if waiting.started.elapsed() >= waiting.timeout {
            let route = self.waiting.take().unwrap();
            self.notify(
                Tone::Warning,
                "travel.failed",
                &[
                    ("server", &route.target),
                    ("current", &self.backend.id.clone()),
                ],
            )
            .await?;
        }
        Ok(())
    }
}
