use super::session::Session;
use anyhow::Result;
use harness_extension_api::{Event, WorldRequest};

impl Session {
    pub(super) async fn world_request(&mut self, owner: &str, request: WorldRequest) -> Result<()> {
        let mut input = self.network.snapshot(
            &self.player,
            Event::WorldResult,
            &self.backend.id,
            &request.id,
        );
        let server = &self.backend.id;
        let supported = self
            .network
            .sample(server)
            .is_some_and(|(health, _)| health.capabilities.iter().any(|name| name == "world"));
        let body =
            serde_json::json!({"admission":&self.backend.admission,"operation":request.operation});
        input.arguments = if !supported {
            serde_json::json!({"error":"unsupported"})
        } else {
            self.network
                .post(server, "/world", &body)
                .await
                .unwrap_or_else(|_| serde_json::json!({"error":"unavailable"}))
        };
        let result = self
            .network
            .extensions
            .dispatch_for(input, Some(owner))
            .await;
        Box::pin(self.apply(result)).await
    }
}
