use super::control::Network;
use crate::protocol::configuration::Backend;
use harness_commands::Node;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::time::Duration;
use uuid::Uuid;

#[derive(Deserialize)]
struct Access {
    operator: bool,
    grants: BTreeSet<String>,
}

fn collect_permissions(node: &Node, grants: &mut BTreeSet<String>) {
    if let Some(name) = &node.permission {
        grants.insert(name.clone());
    }
    for child in &node.children {
        collect_permissions(child, grants);
    }
}

impl Network {
    pub async fn refresh_permissions(&self, backend: &Backend) {
        self.refresh_access(&backend.id, &backend.admission).await;
    }

    async fn lookup(
        &self,
        server: &str,
        admission: &super::control::Admission,
    ) -> anyhow::Result<BTreeSet<String>> {
        let (health, _) = self
            .sample(server)
            .ok_or_else(|| anyhow::anyhow!("Missing health sample"))?;
        anyhow::ensure!(
            health.boot == admission.boot && health.capabilities.iter().any(|c| c == "permissions"),
            "Permissions unavailable"
        );
        let access = self
            .post::<Access>(server, "/permissions", admission)
            .await?;
        let mut grants = access.grants;
        grants.retain(|name| name != "*" && !name.is_empty() && name.len() <= 128);
        if access.operator {
            grants.insert("*".into());
            for root in self.commands.roots.values() {
                collect_permissions(root, &mut grants);
            }
        }
        Ok(grants)
    }

    async fn refresh_access(&self, server: &str, admission: &super::control::Admission) {
        let grants =
            tokio::time::timeout(Duration::from_millis(500), self.lookup(server, admission))
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
        self.telemetry.update_permissions(admission, grants);
    }

    // Web requests require a fresh answer. A timeout must never be treated as a
    // successful lookup with no grants or overwrite the game's own cached access.
    pub async fn verified_permissions(
        &self,
        id: Uuid,
        previous: &str,
    ) -> anyhow::Result<(String, BTreeSet<String>)> {
        if let Some((server, admission)) = self.telemetry.active_admission(id) {
            let grants = self.lookup(&server, &admission).await?;
            anyhow::ensure!(
                self.telemetry
                    .active_admission(id)
                    .is_some_and(|(_, current)| current.ticket == admission.ticket),
                "Player switched servers during lookup"
            );
            return Ok((server, grants));
        }
        let (health, _) = self
            .sample(previous)
            .ok_or_else(|| anyhow::anyhow!("Missing health sample"))?;
        anyhow::ensure!(
            health.capabilities.iter().any(|c| c == "permissions"),
            "Permissions unavailable"
        );
        let mut grants = BTreeSet::new();
        if health.operators.contains(&id) {
            grants.insert("*".into());
        }
        Ok((previous.to_owned(), grants))
    }

    pub fn permissions(&self, player: Uuid, server: &str) -> BTreeSet<String> {
        self.telemetry.permissions(player, server)
    }

    pub fn has_permission(&self, player: Uuid, server: &str, permission: &str) -> bool {
        let grants = self.permissions(player, server);
        grants.contains("*") || grants.contains(permission)
    }

    pub fn can_join(&self, player: Uuid, server: &str, permission: &str) -> bool {
        self.sample(server)
            .is_some_and(|(health, _)| health.operators.contains(&player))
            || self.has_permission(player, &self.telemetry.server(player), permission)
    }
}
