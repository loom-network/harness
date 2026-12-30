use crate::Effect;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Audience {
    pub players: Option<Vec<Uuid>>,
    pub server: Option<String>,
    pub group: Option<String>,
    pub party: bool,
    pub region: Option<i64>,
    pub permission: Option<String>,
    pub exclude: Vec<Uuid>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Broadcast {
    pub audience: Audience,
    pub effect: Effect,
    pub receipt: Option<Uuid>,
}

impl Broadcast {
    pub fn valid(&self) -> bool {
        self.audience
            .players
            .as_ref()
            .is_none_or(|p| p.len() <= 512)
            && self.audience.exclude.len() <= 512
            && matches!(
                self.effect,
                Effect::Chat { .. }
                    | Effect::ActionBar { .. }
                    | Effect::Title { .. }
                    | Effect::ClearTitle
                    | Effect::Tab { .. }
                    | Effect::Sound { .. }
                    | Effect::StopSound { .. }
                    | Effect::Particle { .. }
                    | Effect::BossBar { .. }
                    | Effect::RemoveBossBar { .. }
            )
    }
}
