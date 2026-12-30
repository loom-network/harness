use super::process::Process;
use crate::routing::control::{Health, Network};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Idle {
    observed: Option<(Uuid, Instant)>,
    retry_at: Option<Instant>,
    retiring: bool,
}

impl Idle {
    pub(super) fn reset_observation(&mut self) {
        self.observed = None;
    }

    fn due(&mut self, health: &Health, timeout: Duration) -> Option<Uuid> {
        let now = Instant::now();
        if !health.ready
            || health.draining
            || health.players != 0
            || health.reserved != 0
            || !health
                .capabilities
                .iter()
                .any(|cap| cap == "instance_retirement")
        {
            self.reset_observation();
            return None;
        }
        let (boot, since) = self.observed.unwrap_or((health.boot, now));
        if boot != health.boot {
            self.observed = Some((health.boot, now));
            return None;
        }
        self.observed = Some((boot, since));
        (!self.retiring
            && now.duration_since(since) >= timeout
            && self.retry_at.is_none_or(|retry| now >= retry))
        .then_some(boot)
    }
}

pub(super) async fn tick(
    network: &Network,
    process: &mut Process,
    id: &str,
    health: Option<&Health>,
    timeout: Duration,
) {
    let Some(health) = health else {
        process.reset_idle();
        return;
    };
    let Some((launch, idle)) = process.retirement(health.boot) else {
        return;
    };
    let Some(boot) = idle.due(health, timeout) else {
        return;
    };
    idle.retry_at = Some(Instant::now() + Duration::from_secs(5));
    let result = network
        .post::<String>(
            id,
            "/retire",
            &serde_json::json!({"boot": boot, "launch": launch}),
        )
        .await;
    match result {
        Ok(status) if status == "ok" => {
            idle.retiring = true;
            eprintln!("Retiring idle Loom server {id}");
        }
        Ok(_) => {}
        Err(error) => eprintln!("Could not confirm retirement of {id}: {error:#}"),
    }
}
