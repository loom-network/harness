use super::{Record, Telemetry, Trace};
use uuid::Uuid;

impl Trace {
    pub(crate) fn id(&self) -> Uuid {
        self.record.as_ref().unwrap().trace_id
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
            "success":self.success,"elapsedMs":self.elapsed_ms
        })
    }
}

impl Telemetry {
    pub fn last_transfer(&self, player: Uuid) -> Option<serde_json::Value> {
        self.0
            .lock()
            .unwrap()
            .history
            .get(&player)?
            .back()
            .map(Record::summary)
    }
}
