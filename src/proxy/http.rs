use super::session::Session;
use anyhow::{Result, ensure};
use harness_extension_api::{Event, HttpRequest};
use serde_json::{Value, json};
use std::time::Duration;

impl Session {
    pub(super) async fn image_bytes(&self, owner: &str, endpoint: &str) -> Result<Vec<u8>> {
        let target = self
            .network
            .config
            .endpoints
            .get(endpoint)
            .filter(|e| e.addon == owner && !e.post)
            .ok_or_else(|| anyhow::anyhow!("Unknown image endpoint"))?;
        let mut response = self
            .network
            .http
            .get(&target.url)
            .timeout(Duration::from_secs(2))
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 8 * 1024 * 1024,
                "Image too large"
            );
            bytes.extend(&chunk);
        }
        Ok(bytes)
    }

    async fn fetch(&self, owner: &str, request: &HttpRequest) -> Result<Value> {
        let endpoint = self
            .network
            .config
            .endpoints
            .get(&request.endpoint)
            .filter(|e| e.addon == owner)
            .ok_or_else(|| anyhow::anyhow!("Unknown endpoint"))?;
        let client = &self.network.http;
        let builder = if endpoint.post {
            let payload = request
                .body
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Missing body"))?;
            ensure!(payload.to_string().len() <= 16384, "Body too large");
            client.post(&endpoint.url).json(payload)
        } else {
            ensure!(request.body.is_none(), "Unexpected body");
            client.get(&endpoint.url)
        };
        let mut response = builder.timeout(Duration::from_secs(2)).send().await?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(bytes.len() + chunk.len() <= 32768, "Response too large");
            bytes.extend(&chunk);
        }
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        Ok(json!({"status":status,"body":body}))
    }

    pub(super) async fn http_request(&mut self, owner: &str, request: HttpRequest) -> Result<()> {
        let mut input = self.network.snapshot(
            &self.player,
            Event::HttpResult,
            &self.backend.id,
            &request.id,
        );
        input.arguments = self
            .fetch(owner, &request)
            .await
            .unwrap_or_else(|_| json!({"error":"unavailable"}));
        let result = self
            .network
            .extensions
            .dispatch_for(input, Some(owner))
            .await;
        Box::pin(self.apply(result)).await
    }
}
