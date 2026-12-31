use super::{App, Failure, Result, api::Operation};
use crate::protocol::client::ClientProtocol;
use harness_extension_api::{Event, Input};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

impl App {
    pub(super) async fn run(&self, input: Input, operation: Operation) -> Result<Value> {
        let app = self.clone();
        tokio::spawn(async move { app.perform_audited(input, operation).await })
            .await
            .map_err(|_| Failure::Unavailable)?
    }

    async fn perform_audited(&self, mut input: Input, operation: Operation) -> Result<Value> {
        let data = serde_json::to_value(&operation).map_err(|_| Failure::Invalid)?;
        let result = self.perform(operation).await;
        if data["apply"] != false {
            input.event = Event::WebResult;
            input.argument = data["type"].as_str().unwrap_or_default().to_string();
            input.arguments = json!({
                "action": data["type"], "target": data["server"].as_str().or_else(||data["name"].as_str()).unwrap_or("proxy"),
                "success": result.is_ok(), "name": input.name
            });
            let current = self.runtime.snapshot();
            current
                .extensions
                .dispatch_for(input, Some(&self.owner))
                .await;
        }
        result
    }

    async fn perform(&self, operation: Operation) -> Result<Value> {
        match operation {
            Operation::ServerList {
                revision,
                settings,
                apply,
            } => {
                settings
                    .validate()
                    .map_err(|error| Failure::Validation(error.to_string()))?;
                if apply == Some(false) {
                    let network = self.runtime.snapshot();
                    let status = network.listing_status(
                        "",
                        ClientProtocol::Java1211,
                        network.telemetry.session_count(),
                    );
                    return Ok(settings.preview(status)?);
                }
                let revision = self
                    .runtime
                    .update_server_list(revision, settings.clone())
                    .await?
                    .ok_or(Failure::Conflict)?;
                return Ok(json!({"revision":revision,"settings":settings}));
            }
            Operation::Settings {
                name,
                revision,
                changes,
                apply,
            } => {
                return self.settings(&name, revision, Some(changes), apply).await;
            }
            Operation::Rollback { name, revision } => {
                return self.settings(&name, revision, None, true).await;
            }
            Operation::Drain { server } => {
                self.runtime.set_drain(&server, "drain", true).await?;
            }
            Operation::Reopen { server } => {
                self.runtime.set_drain(&server, "reopen", true).await?;
            }
            Operation::RestartManaged { server, boot } => {
                let health =
                    self.runtime
                        .restart_managed(&server, boot)
                        .await
                        .map_err(|error| {
                            eprintln!("Managed Loom restart for {server}: {error:#}");
                            Failure::Validation(error.to_string())
                        })?;
                return Ok(json!({"boot":health.boot}));
            }
            Operation::Evacuate {
                server,
                target,
                limit,
            } => {
                let (queued, remaining) = self
                    .runtime
                    .evacuate(&server, &target, limit)
                    .await
                    .map_err(|err| Failure::Validation(err.to_string()))?;
                return Ok(json!({"queued":queued,"remaining":remaining}));
            }
            Operation::ProxyDrain => self.runtime.draining.store(true, Ordering::Release),
            Operation::ProxyReopen => self.runtime.draining.store(false, Ordering::Release),
            Operation::Reload => {
                self.runtime.reload().await?;
            }
        }
        Ok(Value::Null)
    }
}
