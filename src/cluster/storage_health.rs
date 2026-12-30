use super::Cluster;
use harness_coordination::Request;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(super) fn watch(cluster: Cluster) -> Arc<AtomicBool> {
    let healthy = Arc::new(AtomicBool::new(false));
    let state = healthy.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            let probe =
                tokio::time::timeout(Duration::from_millis(400), cluster.call(Request::Probe));
            state.store(
                probe.await.is_ok_and(|result| result.is_ok()),
                Ordering::Release,
            );
        }
    });
    healthy
}
