use super::{SessionInfo, Telemetry};
use crate::routing::control::Admission;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use uuid::Uuid;

impl SessionInfo {
    pub(crate) fn ticket(&self) -> Uuid {
        self.admission.ticket
    }
}

impl Telemetry {
    pub fn update_permissions(&self, admission: &Admission, grants: BTreeSet<String>) {
        if let Some(session) = self.0.lock().unwrap().sessions.get_mut(&admission.player)
            && session.admission.ticket == admission.ticket
            && session.info.session == admission.session
        {
            session.permissions = Some((Instant::now(), grants));
        }
    }

    pub fn active_admission(&self, player: Uuid) -> Option<(String, Admission)> {
        self.0
            .lock()
            .unwrap()
            .sessions
            .get(&player)
            .map(|entry| (entry.server.clone(), entry.admission.clone()))
    }

    pub fn permissions(&self, player: Uuid, server: &str) -> BTreeSet<String> {
        self.0
            .lock()
            .unwrap()
            .sessions
            .get(&player)
            .filter(|session| session.server == server)
            .and_then(|session| session.permissions.as_ref())
            .filter(|(time, _)| time.elapsed() < Duration::from_secs(3))
            .map(|(_, grants)| grants.clone())
            .unwrap_or_default()
    }
}
