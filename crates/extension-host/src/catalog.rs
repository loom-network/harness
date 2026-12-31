use super::Extensions;
use anyhow::{Context, Result, ensure};
use harness_commands::Node;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn commands(
    node: &Node,
    parent: &str,
    paths: &mut Vec<String>,
    permissions: &mut BTreeSet<String>,
) {
    let path = if parent.is_empty() {
        node.name.clone()
    } else {
        format!("{parent} {}", node.name)
    };
    if let Some(permission) = &node.permission {
        permissions.insert(permission.clone());
    }
    if node.executable || node.redirect.is_some() {
        paths.push(path.clone());
    }
    for child in &node.children {
        commands(child, &path, paths, permissions);
    }
}

impl Extensions {
    pub fn catalog(&self, revision: u64) -> Vec<Value> {
        self.plugins
            .iter()
            .map(|plugin| {
                let d = &plugin.descriptor;
                let mut paths = Vec::new();
                let mut permissions = BTreeSet::new();
                for root in &d.command_tree {
                    commands(root, "", &mut paths, &mut permissions);
                }
                for name in &d.commands {
                    if !d.command_tree.iter().any(|node| node.name == *name) {
                        paths.push(name.clone());
                    }
                }
                let mut settings = Map::new();
                let mut editable = Vec::new();
                if let Some(schema) = &d.settings {
                    for (key, value) in &schema.defaults {
                        if schema.env.contains_key(key) {
                            continue;
                        }
                        let current = d
                            .config
                            .as_ref()
                            .and_then(|config| config.get(key))
                            .unwrap_or(value);
                        settings.insert(key.clone(), current.clone());
                        editable.push(key);
                    }
                }
                let dependencies: Vec<_> = self
                    .plugins
                    .iter()
                    .filter(|p| {
                        d.addon_dependencies.declares(&p.descriptor.name)
                            || d.requires
                                .keys()
                                .any(|name| p.descriptor.provides.contains_key(name))
                    })
                    .map(|p| &p.descriptor.name)
                    .collect();
                json!({
                    "name":d.name, "commands":paths,"permissions":permissions,
                    "requires":d.requires.keys().collect::<Vec<_>>(),
                    "provides":d.provides.keys().collect::<Vec<_>>(),
                    "dependencies":dependencies, "settings":settings, "editable":editable,
                    "revision": revision
                })
            })
            .collect()
    }

    pub fn validate_settings(
        &self,
        name: &str,
        changes: &Map<String, Value>,
    ) -> Result<(Value, Value, Value)> {
        let descriptor = &self
            .plugins
            .iter()
            .find(|p| p.descriptor.name == name)
            .context("Unknown addon")?
            .descriptor;
        let schema = descriptor
            .settings
            .as_ref()
            .context("This addon has no editable settings")?;
        let mut data = descriptor
            .config
            .as_ref()
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        data.retain(|key, _| !schema.env.contains_key(key));
        let before = data.clone();
        for (key, value) in changes {
            ensure!(
                !schema.env.contains_key(key),
                "Environment-managed settings cannot be edited"
            );
            ensure!(schema.defaults.contains_key(key), "Unknown setting {key}");
            data.insert(key.clone(), value.clone());
        }
        schema.validate(data.clone())?;
        let after = data.clone();
        data.insert("version".into(), json!(schema.version));
        Ok((
            Value::Object(before),
            Value::Object(after),
            Value::Object(data),
        ))
    }
}
