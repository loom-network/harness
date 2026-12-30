use super::{Descriptor, Extensions};
use anyhow::{Result, ensure};
use harness_extension_api::{Event, Input};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Page {
    id: String,
    title: String,
    permission: Option<String>,
}

pub(super) fn validate(descriptor: &Descriptor) -> Result<()> {
    let mut names = BTreeSet::new();
    ensure!(descriptor.pages.len() <= 16, "Too many addon pages");
    for page in &descriptor.pages {
        ensure!(
            harness_store::identifier(&page.id)
                && names.insert(&page.id)
                && !page.title.trim().is_empty()
                && page.title.len() <= 80
                && page
                    .permission
                    .as_ref()
                    .is_none_or(|p| !p.is_empty() && p.len() <= 128),
            "Invalid addon page"
        );
    }
    Ok(())
}

impl Page {
    fn allowed(&self, permissions: &[String]) -> bool {
        self.permission
            .as_ref()
            .is_none_or(|p| permissions.iter().any(|name| name == "*" || name == p))
    }
}

impl Extensions {
    pub fn pages(&self, permissions: &[String]) -> Vec<Value> {
        self.plugins
            .iter()
            .flat_map(|plugin| {
                let descriptor = &plugin.descriptor;
                descriptor
                    .pages
                    .iter()
                    .filter(|page| page.allowed(permissions))
                    .map(|page| json!({"addon":descriptor.name,"id":page.id,"title":page.title}))
            })
            .collect()
    }

    pub async fn page(&self, addon: &str, id: &str, mut input: Input) -> Result<Value> {
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.descriptor.name == addon)
            .ok_or_else(|| anyhow::anyhow!("Unknown provider"))?;
        let page = plugin
            .descriptor
            .pages
            .iter()
            .find(|p| p.id == id && p.allowed(&input.permissions))
            .ok_or_else(|| anyhow::anyhow!("Unknown or restricted page"))?;
        input.event = Event::WebPage;
        input.config = plugin.descriptor.config.clone();
        input.argument = page.id.clone();
        input.arguments = Value::Null;
        input.network = None;
        input.lang.clear();
        let output = plugin.handle(input).await?;
        let reply = output
            .reply
            .ok_or_else(|| anyhow::anyhow!("Missing page reply"))?;
        let columns = reply["columns"]
            .as_array()
            .filter(|c| {
                !c.is_empty()
                    && c.len() <= 16
                    && c.iter()
                        .all(|v| v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 80))
            })
            .ok_or_else(|| anyhow::anyhow!("Invalid page columns"))?;
        let rows = reply["rows"]
            .as_array()
            .filter(|rows| {
                rows.len() <= 256
                    && rows.iter().all(|r| {
                        r.as_array().is_some_and(|cells| {
                            cells.len() == columns.len()
                                && cells
                                    .iter()
                                    .all(|item| !item.is_array() && !item.is_object())
                        })
                    })
            })
            .ok_or_else(|| anyhow::anyhow!("Invalid page rows"))?;
        Ok(json!({"title":page.title,"columns":columns,"rows":rows}))
    }
}
