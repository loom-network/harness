use super::{
    App, Failure, Result,
    api::{Identity, Reply},
};
use crate::routing::control::Network;
use harness_extension_api::{Event, Input, VERSION};
use serde_json::Value;
use uuid::Uuid;

impl App {
    async fn call(&self, network: &Network, input: Input) -> Result<Value> {
        let output = network
            .extensions
            .dispatch_for(input, Some(&self.owner))
            .await;
        output.reply.ok_or(Failure::Unavailable)
    }

    async fn identify(&self, network: &Network, input: &mut Input, actor: &Identity) -> Result<()> {
        let (server, grants) = network
            .verified_permissions(actor.id, &actor.server)
            .await?;
        input.server = server;
        input.permissions = grants.into_iter().collect();
        let permission = |suffix: &str| {
            input
                .permissions
                .iter()
                .any(|p| p == "*" || p == &format!("harness.{}.{suffix}", self.owner))
        };
        if !permission("view") && !permission("manage") {
            return Err(Failure::Forbidden);
        }
        input.name = network
            .telemetry
            .active_admission(actor.id)
            .map(|(_, entry)| entry.name)
            .or_else(|| actor.name.clone())
            .unwrap_or_default();
        input.player = actor.id;
        input.arguments["authenticated"] = Value::Bool(true);
        Ok(())
    }

    pub async fn dispatch(&self, args: Value) -> Result<Reply> {
        let network = self.runtime.snapshot();
        let mut input = Input {
            version: VERSION,
            now: super::now() / 1000,
            event_id: Uuid::new_v4(),
            event: Event::WebRequest,
            player: Uuid::nil(),
            session: Uuid::nil(),
            name: String::new(),
            locale: None,
            lang: Default::default(),
            server: String::new(),
            argument: String::new(),
            state: None,
            config: None,
            store: Default::default(),
            arguments: args,
            path: Vec::new(),
            permissions: Vec::new(),
            targets: Vec::new(),
            network: None,
            interaction: None,
        };
        if input.arguments["preview"] == true {
            input.arguments["metrics"] = self.metrics(&network, None);
        }
        let first = self.call(&network, input.clone()).await?;
        let Some(identity) = first.get("authenticate") else {
            let reply: Reply = serde_json::from_value(first).map_err(|_| Failure::Unavailable)?;
            if reply.read.is_some()
                || reply.operation.is_some()
                || reply.token.as_ref().is_some_and(|value| !value.is_empty())
            {
                return Err(Failure::Forbidden);
            }
            return Ok(reply);
        };
        let actor: Identity =
            serde_json::from_value(identity.clone()).map_err(|_| Failure::Invalid)?;
        self.identify(&network, &mut input, &actor).await?;
        input.arguments["metrics"] = self.metrics(&network, Some(actor.history));
        if let Some(inspection) = actor.inspect {
            input.arguments["metrics"]["inspection"] = self.inspect(&network, inspection).await?;
        }
        let result = self.call(&network, input.clone()).await?;
        let mut reply: Reply = serde_json::from_value(result).map_err(|error| {
            eprintln!("Invalid web response for {}: {error}", self.owner);
            Failure::Unavailable
        })?;
        if let Some(read) = reply.read.take() {
            if input.arguments["method"] != "GET" || reply.operation.is_some() {
                return Err(Failure::Invalid);
            }
            reply.body = self.read(&network, input.clone(), read).await?;
        }
        if let Some(operation) = reply.operation.take() {
            if input.arguments["method"] != "POST"
                || !input
                    .permissions
                    .iter()
                    .any(|p| p == "*" || p == &format!("harness.{}.manage", self.owner))
            {
                return Err(Failure::Forbidden);
            }
            reply.body = self.run(input, operation).await?;
        }
        Ok(reply)
    }
}
