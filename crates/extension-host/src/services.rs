use super::{Extensions, Plugin};
use anyhow::{Context, Result, ensure};
use harness_extension_api::{Call, Event, Input, Output};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn order(plugins: &mut Vec<Plugin>) -> Result<()> {
    let installed = super::dependencies::validate(plugins)?;
    let mut ready_addons = HashSet::new();
    let mut providers = HashMap::new();
    for plugin in plugins.iter() {
        let descriptor = &plugin.descriptor;
        for (name, consumers) in &descriptor.service_consumers {
            ensure!(
                descriptor.provides.contains_key(name)
                    && !consumers.is_empty()
                    && consumers.len() <= 32
                    && consumers.iter().all(|name| harness_store::identifier(name)),
                "Invalid consumer list for service {name}"
            );
        }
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
                && plugin
                    .descriptor
                    .addon_dependencies
                    .ready(&installed, &ready_addons)
        });
        let Some(index) = index else {
            anyhow::bail!(
                "Missing, incompatible or cyclic addon or service dependencies for {}",
                pending[0].descriptor.name
            );
        };
        let plugin = pending.remove(index);
        ready_addons.insert(plugin.descriptor.name.clone());
        ready.extend(plugin.descriptor.provides.clone());
        plugins.push(plugin);
    }
    Ok(())
}

impl Extensions {
    fn provider(&self, call: &Call) -> Option<&Plugin> {
        self.plugins
            .iter()
            .find(|p| p.descriptor.provides.get(&call.service) == Some(&call.version))
    }

    pub fn service_versions(&self, owner: &str) -> BTreeMap<String, u16> {
        let Some(caller) = self
            .plugins
            .iter()
            .find(|p| p.descriptor.name == owner && p.descriptor.capabilities.contains("services"))
        else {
            return BTreeMap::new();
        };
        self.plugins
            .iter()
            .flat_map(|provider| {
                provider
                    .descriptor
                    .provides
                    .iter()
                    .filter(|(name, version)| {
                        caller
                            .descriptor
                            .addon_dependencies
                            .declares(&provider.descriptor.name)
                            || caller.descriptor.requires.get(*name) == Some(*version)
                            || provider
                                .descriptor
                                .service_consumers
                                .get(*name)
                                .is_some_and(|consumers| consumers.contains(owner))
                    })
                    .map(|(name, version)| (name.clone(), *version))
            })
            .collect()
    }

    async fn call(
        &self,
        provider: &Plugin,
        mut input: Input,
        caller: &str,
        call: &Call,
    ) -> Result<Output> {
        input.event = Event::Service;
        input.argument = call.method.clone();
        input.path.clear();
        input.arguments = json!({"caller":caller, "call":call});
        input.config = provider.descriptor.config.clone();
        if !provider.descriptor.capabilities.contains("network") {
            input.network = None;
        } else if let Some(visible) = self.presence(&input).await.visible
            && let Some(network) = input.network.as_mut()
        {
            network.players.retain(|p| visible.contains(&p.id));
        }
        provider.handle(input).await
    }

    pub async fn read_service(&self, input: Input, caller: &str, call: Call) -> Result<Value> {
        ensure!(call.valid(), "Invalid service request");
        ensure!(
            self.service_versions(caller).get(&call.service) == Some(&call.version),
            "Unresolved service dependency"
        );
        let provider = self.provider(&call).context("Service unavailable")?;
        let reply = self
            .call(provider, input, caller, &call)
            .await?
            .reply
            .context("Missing service reply")?;
        ensure!(
            serde_json::to_vec(&reply)?.len() <= 65_536,
            "Service reply exceeds 64 KiB"
        );
        Ok(reply)
    }

    pub async fn invoke(&self, mut input: Input, caller: &str, call: Call) -> Output {
        let mut response = None;
        let mut error = Some("unavailable");
        if let Some(provider) = self.provider(&call) {
            match self.call(provider, input.clone(), caller, &call).await {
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
        input.argument = call.method;
        input.path.clear();
        input.arguments = serde_json::json!({"id":call.id, "service":call.service,
            "value":response, "error":error});
        self.dispatch_for(input, Some(caller)).await
    }
}
