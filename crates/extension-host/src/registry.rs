use super::Extensions;
use std::path::PathBuf;
impl Extensions {
    pub fn has_web_api(&self, owner: &str) -> bool {
        self.plugins.iter().any(|plugin| {
            let d = &plugin.descriptor;
            d.name == owner && d.web.is_some() && d.capabilities.contains("web")
        })
    }

    pub fn stats(&self) -> Vec<serde_json::Value> {
        self.plugins
            .iter()
            .map(|plugin| plugin.metrics.snapshot(&plugin.descriptor.name))
            .collect()
    }

    pub fn inspect(&self) -> Vec<String> {
        self.plugins
            .iter()
            .map(|plugin| format!("{} {}", plugin.descriptor.name, plugin.metrics.summary()))
            .collect()
    }

    pub fn can_broadcast(&self, owner: &str) -> bool {
        self.plugins.iter().any(|p| {
            p.descriptor.name == owner
                && p.descriptor.capabilities.contains("network")
                && p.descriptor.capabilities.contains("ui")
        })
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn needs_directory(&self) -> bool {
        self.plugins
            .iter()
            .any(|p| p.descriptor.capabilities.contains("network"))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.plugins
            .iter()
            .map(|plugin| plugin.descriptor.name.as_str())
    }

    pub fn command_nodes(&self) -> Vec<harness_commands::Node> {
        use harness_commands::{Argument, Node};
        let mut nodes = Vec::new();
        for plugin in &self.plugins {
            let descriptor = &plugin.descriptor;
            for name in &descriptor.commands {
                let node = descriptor
                    .command_tree
                    .iter()
                    .find(|n| n.name == *name)
                    .cloned()
                    .unwrap_or_else(|| {
                        Node::literal(name)
                            .runs()
                            .then(Node::arg("arguments", Argument::Greedy).runs())
                    });
                nodes.push(node);
            }
        }
        nodes
    }
    pub fn web_apps(
        &self,
    ) -> impl Iterator<Item = (&str, &std::path::Path, &harness_web::Declaration)> {
        self.plugins.iter().filter_map(|plugin| {
            let descriptor = &plugin.descriptor;
            Some((
                descriptor.name.as_str(),
                descriptor.project.as_deref()?,
                descriptor.web.as_ref()?,
            ))
        })
    }

    pub fn asset_roots(&self) -> Vec<PathBuf> {
        self.plugins
            .iter()
            .filter_map(|plugin| plugin.descriptor.assets.clone())
            .collect()
    }
    fn command_plugin(&self, command: &str) -> Option<&super::Plugin> {
        self.plugins.iter().find(|plugin| {
            plugin
                .descriptor
                .commands
                .iter()
                .any(|name| name == command)
        })
    }

    pub fn command_owner(&self, command: &str) -> Option<&str> {
        self.command_plugin(command)
            .map(|plugin| plugin.descriptor.name.as_str())
    }

    pub fn command_description(
        &self,
        command: &str,
        locale: Option<&str>,
        key: &str,
    ) -> Option<String> {
        let plugin = self.command_plugin(command)?;
        Some(plugin.descriptor.catalog.plain_for(locale, key))
    }

    pub fn handles(&self, command: &str) -> bool {
        self.command_plugin(command).is_some()
    }
}
