use super::Session;
use anyhow::Result;
use harness_coordination::{Notice, Request};
use harness_extension_api::{Broadcast, Presentation};

impl Session {
    pub(super) async fn relay(&self, owner: &str, request: &Broadcast) -> usize {
        let Some(cluster) = &self.network.cluster else {
            return 0;
        };
        if request
            .audience
            .players
            .as_ref()
            .is_some_and(|ids| ids.is_empty())
        {
            return 0;
        }
        let Ok(payload) = serde_json::to_value(request) else {
            return 0;
        };
        let notice = Notice {
            owner: owner.into(),
            payload,
            targets: request.audience.players.clone(),
            server: request.audience.server.clone(),
            exclude: request.audience.exclude.clone(),
        };
        let id = cluster.identity(self.player.profile.player, self.player.session);
        match cluster.call(Request::Broadcast { id, notice }).await {
            Ok(reply) => reply.queued,
            Err(error) => {
                eprintln!("Cluster relay unavailable: {error}");
                0
            }
        }
    }

    pub(in crate::proxy) async fn receive_relay(&mut self, messages: Vec<Notice>) -> Result<()> {
        for message in messages {
            let Ok(request) = serde_json::from_value::<Broadcast>(message.payload) else {
                continue;
            };
            if self.network.extensions.can_broadcast(&message.owner)
                && request.valid()
                && self.network.matches(
                    &request.audience,
                    self.player.profile.player,
                    &self.backend.id,
                )
            {
                self.present(Presentation {
                    owner: message.owner,
                    assets: None,
                    effect: request.effect,
                })
                .await?;
            }
        }
        Ok(())
    }
}
