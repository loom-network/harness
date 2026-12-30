use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[derive(Default)]
pub struct Metrics {
    calls: AtomicU64,
    failures: AtomicU64,
    timeouts: AtomicU64,
    elapsed: AtomicU64,
    slowest: AtomicU64,
}

impl Metrics {
    pub fn record(&self, start: Instant, failed: bool, timed_out: bool) {
        let elapsed = start.elapsed().as_micros() as u64;
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.elapsed.fetch_add(elapsed, Ordering::Relaxed);
        self.slowest.fetch_max(elapsed, Ordering::Relaxed);
        if timed_out {
            self.timeouts.fetch_add(1, Ordering::Relaxed);
        }
        if failed {
            self.failures.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self, name: &str) -> serde_json::Value {
        let calls = self.calls.load(Ordering::Relaxed);
        serde_json::json!({
            "name": name, "calls": calls, "failed": self.failures.load(Ordering::Relaxed),
            "timeouts": self.timeouts.load(Ordering::Relaxed),
            "avgUs": self.elapsed.load(Ordering::Relaxed) / calls.max(1),
            "maxUs": self.slowest.load(Ordering::Relaxed)
        })
    }

    pub fn summary(&self) -> String {
        let calls = self.calls.load(Ordering::Relaxed);
        let total = self.elapsed.load(Ordering::Relaxed);
        format!(
            "calls={} failed={} avg_us={} max_us={}",
            calls,
            self.failures.load(Ordering::Relaxed),
            total / calls.max(1),
            self.slowest.load(Ordering::Relaxed)
        )
    }
}
