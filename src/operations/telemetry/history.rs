use super::{Record, Stage, Telemetry, Trace};
use std::time::Instant;
use uuid::Uuid;

impl Trace {
    pub(crate) fn id(&self) -> Uuid {
        self.record.as_ref().unwrap().trace_id
    }

    pub(crate) fn protocol(&mut self, protocol: u32) {
        self.record.as_mut().unwrap().protocol = Some(protocol);
    }

    pub(crate) fn reconcile(&mut self, previous: Uuid) {
        self.record.as_mut().unwrap().recovered_from = Some(previous);
        self.stage("handoff reconciliation");
    }
}

impl Record {
    // Exclude original requests and free-form errors from addon history.
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "traceId":self.trace_id,"time":self.time_ms,"kind":self.kind,"source":self.source,"destination":self.destination,
            "success":self.success,"elapsedMs":self.elapsed_ms,"protocol":self.protocol
        })
    }

    pub(crate) fn detail(&self, include_reason: bool) -> serde_json::Value {
        let mut result = self.summary();
        result["revision"] = self.revision.into();
        result["requested"] = self.requested.clone().into();
        result["routes"] = serde_json::json!(self.routes);
        result["stages"] = serde_json::json!(self.stages);
        result["candidates"] = serde_json::json!(self.candidates);
        result["attempts"] = serde_json::json!(self.attempts);
        result["recoveredFrom"] = serde_json::json!(self.recovered_from);
        result["omittedEvents"] = self.omitted_events.into();
        if include_reason {
            result["reason"] = self.reason.clone().into();
        }
        result
    }
}

impl Telemetry {
    pub(crate) fn operation_counts(&self) -> serde_json::Value {
        self.0.lock().unwrap().metrics.snapshot()
    }

    pub(crate) fn waited(&self, duration: std::time::Duration) {
        self.0
            .lock()
            .unwrap()
            .metrics
            .waited(duration.as_secs_f64());
    }

    pub(crate) fn recent_traces(&self, limit: usize) -> Vec<serde_json::Value> {
        self.0
            .lock()
            .unwrap()
            .traces
            .iter()
            .rev()
            .take(limit)
            .map(|record| record.summary())
            .collect()
    }

    pub fn last_transfer(&self, player: Uuid) -> Option<serde_json::Value> {
        self.0
            .lock()
            .unwrap()
            .history
            .get(&player)?
            .back()
            .map(|record| record.summary())
    }
}

impl Trace {
    pub fn player(&mut self, player: Uuid) {
        self.player = Some(player);
    }

    pub fn route(&mut self, requested: &str) {
        let record = self.record.as_mut().unwrap();
        let requested: String = requested.chars().take(64).collect();
        if record.routes.is_empty() {
            record.requested.clone_from(&requested);
        }
        if record.routes.len() < 8 && record.routes.last() != Some(&requested) {
            record.routes.push(requested);
        }
        self.stage("routing");
    }

    pub fn destination(&mut self, name: &str, reason: &str) {
        let record = self.record.as_mut().unwrap();
        record.destination = name.into();
        record.reason = reason.into();
    }

    pub fn stage(&mut self, name: &'static str) {
        let now = Instant::now();
        let stages = &mut self.record.as_mut().unwrap().stages;
        if stages.len() < 64 {
            stages.push(Stage {
                name: self.name,
                ms: now.duration_since(self.stage).as_secs_f64() * 1000.0,
            });
        }
        self.stage = now;
        self.name = name;
    }

    pub fn finish(&mut self, success: bool, reason: &str) {
        if self.record.is_none() {
            return;
        }
        self.stage("complete");
        let mut record = self.record.take().unwrap();
        record.success = success;
        if !success {
            record.reason = reason.chars().take(160).collect();
        }
        record.elapsed_ms = self.started.elapsed().as_secs_f64() * 1000.0;
        self.owner.store(self.player, record);
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.finish(false, "Interrupted");
    }
}
