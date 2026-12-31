use super::Plugin;
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Dependencies {
    required: Vec<String>,
    optional: Vec<String>,
}

impl Dependencies {
    fn names(&self) -> impl Iterator<Item = &String> {
        self.required.iter().chain(&self.optional)
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.names().any(|dependency| dependency == name)
    }

    pub(super) fn ready(&self, installed: &HashSet<String>, ready: &HashSet<String>) -> bool {
        self.names()
            .filter(|name| installed.contains(*name))
            .all(|name| ready.contains(name))
    }
}

pub(super) fn validate(plugins: &[Plugin]) -> Result<HashSet<String>> {
    let installed: HashSet<_> = plugins.iter().map(|p| p.descriptor.name.clone()).collect();
    for plugin in plugins {
        let descriptor = &plugin.descriptor;
        let name = &descriptor.name;
        let dependencies = &descriptor.addon_dependencies;
        let mut seen = HashSet::new();
        for dependency in dependencies.names() {
            ensure!(
                harness_store::identifier(dependency)
                    && dependency != name
                    && seen.insert(dependency)
                    && seen.len() <= 32,
                "Invalid addon dependency {dependency} for {name}"
            );
        }
        for dependency in &dependencies.required {
            ensure!(
                installed.contains(dependency),
                "Addon {name} requires {dependency}"
            );
        }
    }
    Ok(installed)
}
