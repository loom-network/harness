use super::Extensions;
use harness_extension_api::{Event, Input};
use std::collections::BTreeSet;
use uuid::Uuid;

pub struct Presence {
    pub visible: Option<BTreeSet<Uuid>>,
    pub party: Vec<Uuid>,
}

impl Extensions {
    pub async fn presence(&self, input: &Input) -> Presence {
        let mut result = Presence {
            visible: None,
            party: Vec::new(),
        };
        let Some(plugin) = self
            .plugins
            .iter()
            .find(|p| p.descriptor.capabilities.contains("presence"))
        else {
            return result;
        };
        let mut query = input.clone();
        query.event = Event::Presence;
        query.path.clear();
        query.arguments = Default::default();
        query.argument.clear();
        query.network = None;
        query.interaction = None;
        query.config = plugin.descriptor.config.clone();
        result.visible = Some(BTreeSet::from([input.player]));
        if let Ok(output) = plugin.handle(query).await {
            if let Some(players) = output.players {
                result
                    .visible
                    .as_mut()
                    .unwrap()
                    .extend(players.into_values());
            }
            if output.party.len() <= 64 {
                result.party = output.party;
            }
        }
        result
    }
}
