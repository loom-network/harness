use super::control::Network;
use harness_extension_api::{Audience, Broadcast, Presentation};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct Registry(Arc<Mutex<HashMap<Uuid, mpsc::Sender<Delivery>>>>);

pub struct Delivery {
    pub revision: u64,
    pub presentation: Presentation,
    pub audience: Audience,
}

pub struct Inbox {
    registry: Registry,
    id: Uuid,
    pub receiver: mpsc::Receiver<Delivery>,
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.registry.0.lock().unwrap().remove(&self.id);
    }
}

impl Registry {
    pub fn register(&self, id: Uuid) -> Inbox {
        let (sender, receiver) = mpsc::channel(32);
        self.0.lock().unwrap().insert(id, sender);
        Inbox {
            registry: self.clone(),
            id,
            receiver,
        }
    }

    pub fn publish(&self, network: &Network, owner: &str, request: Broadcast) -> usize {
        let mut sent = 0;
        let inboxes = self.0.lock().unwrap();
        for session in network.telemetry.sessions() {
            let id = session.player;
            if !network.matches(&request.audience, id, &session.server) {
                continue;
            }
            let Some(sender) = inboxes.get(&id) else {
                continue;
            };
            let delivery = Delivery {
                revision: network.revision,
                presentation: Presentation {
                    owner: owner.into(),
                    assets: None,
                    effect: request.effect.clone(),
                },
                audience: request.audience.clone(),
            };
            if sender.try_send(delivery).is_ok() {
                sent += 1;
            }
        }
        sent
    }
}

impl Network {
    pub fn matches(&self, filter: &Audience, id: Uuid, server: &str) -> bool {
        filter
            .players
            .as_ref()
            .is_none_or(|players| players.contains(&id))
            && !filter.exclude.contains(&id)
            && filter
                .region
                .is_none_or(|region| self.telemetry.region(id) == Some(region))
            && filter.server.as_deref().is_none_or(|name| name == server)
            && filter.group.as_ref().is_none_or(|group| {
                self.config
                    .groups
                    .get(group)
                    .is_some_and(|members| members.iter().any(|name| name == server))
            })
            && filter
                .permission
                .as_ref()
                .is_none_or(|permission| self.has_permission(id, server, permission))
    }
}
