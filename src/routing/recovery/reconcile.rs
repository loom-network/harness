use crate::operations::telemetry::Trace;
use crate::routing::control::{Admission, Network};
use anyhow::{Context, Result, bail, ensure};
use harness_coordination::{HandoffChange, HandoffEndpoint, HandoffRoute, Request};
use std::time::Duration;
use uuid::Uuid;

impl Network {
    async fn handoff(
        &self,
        player: Uuid,
        session: Uuid,
        change: HandoffChange,
    ) -> Result<Option<HandoffRoute>> {
        if let Some(cluster) = &self.cluster {
            return cluster
                .call(Request::Handoff {
                    id: cluster.identity(player, session),
                    change,
                })
                .await?
                .handoff
                .map(Some)
                .context("Missing handoff state");
        }
        match &self.journal {
            Some(journal) => journal.update(player, change).await.map(Some),
            None => Ok(None),
        }
    }

    pub(crate) async fn recover_join(
        &self,
        player: Uuid,
        session: Uuid,
        trace: &mut Trace,
    ) -> Result<Option<String>> {
        let Some(route) = self.handoff(player, session, HandoffChange::Read).await? else {
            return Ok(None);
        };
        if let Some(endpoint) = route.pending.as_ref().or(route.active.as_ref()) {
            trace.reconcile(endpoint.trace_id);
        }
        if let Some(pending) = &route.pending {
            // If the destination is unreachable, its uncommitted ticket will expire.
            if self.matches_endpoint(pending) {
                let _ = self
                    .action(&pending.server, "/cancel", &admission_for(pending, player))
                    .await;
            }
            self.handoff(player, session, HandoffChange::Cancel(pending.ticket))
                .await?;
        }
        let Some(active) = &route.active else {
            return Ok(None);
        };
        ensure!(
            self.matches_endpoint(active),
            "The recorded recovery server changed endpoints"
        );
        self.retire(active, player)
            .await
            .context("Resolving the previous admission")?;
        Ok(Some(active.server.clone()))
    }

    fn matches_endpoint(&self, endpoint: &HandoffEndpoint) -> bool {
        self.config
            .servers
            .get(&endpoint.server)
            .is_some_and(|server| {
                server.address == endpoint.address && server.control == endpoint.control
            })
    }

    async fn retire(&self, endpoint: &HandoffEndpoint, player: Uuid) -> Result<()> {
        let health = self.health(&endpoint.server).await?;
        if health.boot != endpoint.boot {
            ensure!(
                !health.online.contains(&player),
                "Player has an unexpected admission"
            );
            self.record(health);
            return Ok(());
        }
        let admission = admission_for(endpoint, player);
        self.action(&endpoint.server, "/cancel", &admission).await?;
        self.release(&endpoint.server, &admission).await
    }

    pub(crate) async fn track_prepare(
        &self,
        server: &str,
        admission: &Admission,
        trace_id: Uuid,
    ) -> Result<()> {
        let config = self
            .config
            .servers
            .get(server)
            .context("Unknown destination")?;
        self.change_route(
            admission,
            HandoffChange::Begin(HandoffEndpoint {
                server: server.into(),
                address: config.address,
                control: config.control,
                boot: admission.boot,
                ticket: admission.ticket,
                trace_id,
                session: admission.session,
                generation: admission.generation,
            }),
        )
        .await
    }

    pub(crate) async fn track_commit(&self, admission: &Admission) -> Result<()> {
        self.change_route(admission, HandoffChange::Commit(admission.ticket))
            .await
    }

    pub(crate) async fn cancel_prepare(&self, server: &str, admission: &Admission) -> Result<()> {
        let _ = self.action(server, "/cancel", admission).await;
        self.change_route(admission, HandoffChange::Cancel(admission.ticket))
            .await
    }

    async fn change_route(&self, admission: &Admission, change: HandoffChange) -> Result<()> {
        self.handoff(admission.player, admission.session, change)
            .await?;
        Ok(())
    }

    pub(crate) async fn source_action(
        &self,
        server: &str,
        path: &str,
        admission: &Admission,
    ) -> Result<()> {
        for _ in 0..12 {
            let reply: String = self.post(server, path, admission).await?;
            if reply != "Player region busy" {
                ensure!(reply == "ok", "{reply}");
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        bail!("Player region is still busy")
    }

    pub(crate) async fn close_route(&self, server: &str, admission: &Admission) -> Result<()> {
        let route = self
            .handoff(admission.player, admission.session, HandoffChange::Read)
            .await?;
        if route.is_some_and(|route| route.is_settled_at(admission.ticket)) {
            self.release(server, admission).await?;
            self.change_route(admission, HandoffChange::Forget(admission.ticket))
                .await?;
        }
        Ok(())
    }
}

fn admission_for(endpoint: &HandoffEndpoint, player: Uuid) -> Admission {
    Admission {
        boot: endpoint.boot,
        ticket: endpoint.ticket,
        session: endpoint.session,
        generation: endpoint.generation,
        player,
        name: String::new(),
        properties: Vec::new(),
        spawn: None,
        region: -1,
    }
}
