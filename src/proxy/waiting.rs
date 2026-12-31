use super::session::Session;
use anyhow::{Context, Result};
use harness_coordination::{QueueChange, QueuePosition, Request};
use harness_extension_api::Tone;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(super) struct WaitingRoute {
    target: String,
    started: Instant,
    timeout: Duration,
    queue: Option<QueuePosition>,
}

impl WaitingRoute {
    pub(super) fn from_queue(queue: QueuePosition) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Self {
            target: queue.route.clone(),
            started: Instant::now(),
            timeout: Duration::from_secs(queue.deadline.saturating_sub(now)),
            queue: Some(queue),
        }
    }
}

impl Session {
    pub(super) async fn enter_managed_queue(&mut self, target: &str) -> Result<bool> {
        let timeout = self.network.startup_window(target);
        if timeout.is_zero()
            || !self
                .network
                .can_queue(target, self.player.profile.player, Some(&self.backend.id))
        {
            return Ok(true);
        }
        let queue = self
            .change_queue(QueueChange::Enter {
                route: target.into(),
                source: self.backend.id.clone(),
                timeout_seconds: timeout.as_secs(),
            })
            .await?
            .context("The coordinator did not return a queue position")?;
        let first = queue.position == 1;
        self.waiting = Some(WaitingRoute::from_queue(queue));
        if !first {
            self.notify_waiting_position().await?;
        }
        Ok(first)
    }

    pub(super) fn wait_for_route(&mut self, target: &str) {
        if self.waiting_for(target) {
            return;
        }
        self.waiting = Some(WaitingRoute {
            target: target.into(),
            started: Instant::now(),
            timeout: self.network.startup_window(target),
            queue: None,
        });
    }

    pub(super) fn waiting_for(&self, target: &str) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|waiting| waiting.target == target)
    }

    pub(super) fn record_local_wait(&self, destination: &str) {
        if let Some(waiting) = &self.waiting
            && waiting.queue.is_none()
            && self.network.route_contains(&waiting.target, destination)
        {
            self.network.telemetry.waited(waiting.started.elapsed());
        }
    }

    pub(super) fn queued_for(&self, target: &str) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|waiting| waiting.target == target && waiting.queue.is_some())
    }

    pub(super) async fn notify_waiting_position(&mut self) -> Result<()> {
        let Some(queue) = self
            .waiting
            .as_ref()
            .and_then(|waiting| waiting.queue.clone())
        else {
            return Ok(());
        };
        self.notify(
            Tone::Progress,
            "travel.queue",
            &[
                ("server", &queue.route),
                ("position", &queue.position.to_string()),
            ],
        )
        .await
    }

    pub(super) async fn update_waiting(&mut self, queue: Option<QueuePosition>) -> Result<()> {
        let previous = self
            .waiting
            .as_ref()
            .and_then(|waiting| waiting.queue.as_ref());
        let Some(queue) = queue else {
            if previous.is_some() {
                let route = self.waiting.take().unwrap();
                self.waiting_failed(&route.target).await?;
            }
            return Ok(());
        };
        let changed =
            previous.is_none_or(|old| old.ticket != queue.ticket || old.position != queue.position);
        let arrived = self.backend.id != queue.source
            && self.network.route_contains(&queue.route, &self.backend.id);
        self.waiting = Some(WaitingRoute::from_queue(queue));
        if arrived {
            self.clear_waiting().await?;
        } else if changed {
            self.notify_waiting_position().await?;
        }
        Ok(())
    }

    pub(super) async fn clear_waiting(&mut self) -> Result<()> {
        if let Some(queue) = self
            .waiting
            .as_ref()
            .and_then(|waiting| waiting.queue.as_ref())
        {
            self.change_queue(QueueChange::Leave {
                ticket: queue.ticket,
            })
            .await?;
        }
        self.waiting = None;
        Ok(())
    }

    async fn change_queue(&self, change: QueueChange) -> Result<Option<QueuePosition>> {
        let cluster = self
            .network
            .cluster
            .as_ref()
            .context("The queue coordinator is unavailable")?;
        let id = cluster.identity(self.player.profile.player, self.player.session);
        Ok(cluster.call(Request::Queue { id, change }).await?.waiting)
    }

    async fn waiting_failed(&mut self, target: &str) -> Result<()> {
        self.notify(
            Tone::Warning,
            "travel.failed",
            &[("server", target), ("current", &self.backend.id.clone())],
        )
        .await
    }

    pub(super) async fn poll_waiting_route(&mut self) -> Result<()> {
        let Some(waiting) = &self.waiting else {
            return Ok(());
        };
        if waiting
            .queue
            .as_ref()
            .is_some_and(|queue| queue.position != 1)
        {
            return Ok(());
        }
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
            let target = waiting.target.clone();
            // Keep the transfer's configuration exchange off the heartbeat future's stack.
            return Box::pin(self.switch_ready(&target, false, None, false)).await;
        }
        if waiting.started.elapsed() >= waiting.timeout {
            let target = waiting.target.clone();
            self.clear_waiting().await?;
            self.waiting_failed(&target).await?;
        }
        Ok(())
    }
}
