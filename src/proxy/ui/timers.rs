use super::Session;
use anyhow::Result;
use harness_extension_api::{Event, Timer};
use std::{collections::BTreeMap, time::Duration};
use tokio::time::Instant;

#[derive(Default)]
pub(in crate::proxy) struct Timers {
    tasks: BTreeMap<(String, String), (Instant, Timer)>,
}

impl Timers {
    pub fn install(&mut self, timers: Vec<(String, Timer)>) {
        for (owner, timer) in timers {
            let key = (owner, timer.id.clone());
            self.tasks.remove(&key);
            if let Some(delay) = timer.delay_ms
                && self.tasks.len() < 64
            {
                self.tasks
                    .insert(key, (Instant::now() + Duration::from_millis(delay), timer));
            }
        }
    }

    pub fn clear(&mut self) {
        self.tasks.clear();
    }

    pub async fn wait(&self) {
        if let Some(next) = self.tasks.values().map(|(deadline, _)| *deadline).min() {
            tokio::time::sleep_until(next).await;
        } else {
            std::future::pending::<()>().await;
        }
    }

    fn pop(&mut self) -> Option<(String, Timer)> {
        let now = Instant::now();
        let (key, _) = self
            .tasks
            .iter()
            .filter(|(_, (deadline, _))| *deadline <= now)
            .min_by_key(|(_, (deadline, _))| *deadline)?;
        let key = key.clone();
        let (_, timer) = self.tasks.remove(&key)?;
        if let Some(repeat) = timer.repeat_ms {
            self.tasks.insert(
                key.clone(),
                (now + Duration::from_millis(repeat), timer.clone()),
            );
        }
        Some((key.0, timer))
    }
}

impl Session {
    pub(in crate::proxy) async fn run_timer(&mut self) -> Result<()> {
        if self.runtime.snapshot().revision != self.network.revision {
            return Ok(());
        }
        if let Some((owner, timer)) = self.ui.timers.pop() {
            let mut input =
                self.network
                    .snapshot(&self.player, Event::Timer, &self.backend.id, &timer.id);
            input.arguments = timer.data.unwrap_or_default();
            let output = self
                .network
                .extensions
                .dispatch_for(input, Some(&owner))
                .await;
            self.apply(output).await?;
        }
        Ok(())
    }
}
