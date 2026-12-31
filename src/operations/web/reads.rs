use super::{
    App, Failure, Result,
    api::{Inspection, Read},
};
use crate::routing::control::Network;
use harness_extension_api::Input;
use serde_json::{Value, json};

impl App {
    pub(super) async fn read(
        &self,
        network: &Network,
        input: Input,
        request: Read,
    ) -> Result<Value> {
        match request {
            Read::ServerList => {
                let manager = format!("harness.{}.manage", self.owner);
                if !input.permissions.iter().any(|p| p == "*" || p == &manager) {
                    return Err(Failure::Forbidden);
                }
                Ok(json!({"revision":network.revision,"settings":network.config.server_list}))
            }
            Read::Addons => Ok(self.catalog(network)),
            Read::RoutingTraces => Ok(Value::Array(network.telemetry.recent_traces(64))),
            Read::RoutingTrace { id } => {
                let manager = format!("harness.{}.manage", self.owner);
                let include_reason = input.permissions.iter().any(|p| p == "*" || p == &manager);
                let record = network.telemetry.trace(id).ok_or(Failure::NotFound)?;
                Ok(record.detail(include_reason))
            }
            Read::Maintenance { server } => {
                let health = network.health(&server).await?;
                let owned = network.owns_instance(&health);
                Ok(
                    json!({"boot":health.boot, "ready":health.ready, "draining":health.draining,
                    "players":health.players, "reserved":health.reserved, "managed":owned}),
                )
            }
            Read::Pages => Ok(Value::Array(network.extensions.pages(&input.permissions))),
            Read::Service {
                service,
                version,
                method,
                data,
            } => {
                let call = harness_extension_api::Call {
                    id: uuid::Uuid::new_v4(),
                    service,
                    version,
                    method,
                    data,
                };
                Ok(network
                    .extensions
                    .read_service(input, &self.owner, call)
                    .await?)
            }
            Read::Page { addon, id } => {
                if !network
                    .extensions
                    .pages(&input.permissions)
                    .iter()
                    .any(|page| page["addon"] == addon && page["id"] == id)
                {
                    return Err(Failure::Forbidden);
                }
                Ok(network.extensions.page(&addon, &id, input).await?)
            }
            Read::Regions { server } => {
                let (health, _) = network.sample(&server).ok_or(Failure::Unavailable)?;
                if !health.capabilities.iter().any(|c| c == "regions") {
                    return Err(Failure::Validation(
                        "This server does not report region metrics.".into(),
                    ));
                }
                let mut report: Value = network
                    .post(&server, "/regions", &json!({"boot":health.boot}))
                    .await?;
                if !report["regions"].is_array() {
                    return Err(Failure::Unavailable);
                }
                report["server"] = Value::String(server);
                Ok(report)
            }
        }
    }

    pub(super) async fn inspect(&self, network: &Network, request: Inspection) -> Result<Value> {
        let id = request.id;
        let online = network.telemetry.active_admission(id).is_some();
        let history = network.telemetry.history(id);
        let previous = history
            .iter()
            .find(|record| record.success)
            .map(|record| record.destination.as_str())
            .or(request.previous.as_deref())
            .unwrap_or_default();
        let (server, permissions) = if online || !previous.is_empty() {
            network.verified_permissions(id, previous).await?
        } else {
            (String::new(), Default::default())
        };
        let transfers: Vec<_> = history.iter().map(|r| r.summary()).collect();
        Ok(json!({
            "permissions":permissions,"operator":permissions.contains("*"),"online":online,
            "server":server,"transfers":transfers,"denials":network.telemetry.denials(id)
        }))
    }
}
