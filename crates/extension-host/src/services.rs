use super::{Extensions, Plugin};
use anyhow::{Result, ensure};
use harness_extension_api::{Call, Event, Input, Output};
use std::collections::HashMap;

pub fn order(plugins: &mut Vec<Plugin>) -> Result<()> {
    let mut providers = HashMap::new();
    for plugin in plugins.iter() {
        let descriptor = &plugin.descriptor;
        for (name, version) in &descriptor.provides {
            ensure!(
                descriptor.capabilities.contains("services")
                    && !name.is_empty()
                    && name.len() <= 64
                    && *version > 0
                    && providers.insert(name.clone(), *version).is_none(),
                "Invalid or duplicate service {name}"
            );
        }
    }
    let mut ready = HashMap::new();
    let mut pending = std::mem::take(plugins);
    while !pending.is_empty() {
        let index = pending.iter().position(|plugin| {
            plugin
                .descriptor
                .requires
                .iter()
                .all(|(name, version)| ready.get(name) == Some(version))
        });
        let Some(index) = index else {
            anyhow::bail!(
                "Missing, incompatible or cyclic service dependencies for {}",
                pending[0].descriptor.name
            );
        };
        let plugin = pending.remove(index);
        ready.extend(plugin.descriptor.provides.clone());
        plugins.push(plugin);
    }
    Ok(())
}

impl Extensions {
    pub async fn invoke(&self, mut input: Input, caller: &str, call: Call) -> Output {
        let provider = self
            .plugins
            .iter()
            .find(|p| p.descriptor.provides.get(&call.service) == Some(&call.version));
        input.event = Event::Service;
        input.argument = call.method.clone();
        input.path.clear();
        input.arguments = serde_json::json!({"caller":caller, "call":call});
        let mut response = None;
        let mut error = Some("unavailable");
        if let Some(provider) = provider {
            let mut request = input.clone();
            if let Some(visible) = self.presence(&input).await.visible
                && let Some(network) = request.network.as_mut()
            {
                network.players.retain(|p| visible.contains(&p.id));
            }
            request.config = provider.descriptor.config.clone();
            if !provider.descriptor.capabilities.contains("network") {
                request.network = None;
            }
            let result = provider.handle(request).await;
            match result {
                Ok(output) => {
                    response = output.reply.filter(|v| v.to_string().len() <= 8192);
                    error = if response.is_some() {
                        None
                    } else {
                        Some("missing_reply")
                    };
                }
                Err(failure) if failure.is::<tokio::time::error::Elapsed>() => {
                    error = Some("timeout")
                }
                Err(_) => error = Some("handler_error"),
            }
        }
        input.event = Event::ServiceReply;
        input.arguments = serde_json::json!({"id":call.id, "service":call.service,
            "value":response, "error":error});
        self.dispatch_for(input, Some(caller)).await
    }
}
