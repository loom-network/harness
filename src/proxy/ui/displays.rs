use super::Session;
use anyhow::Result;
use harness_extension_api::Event;
use harness_protocol::{packet::Fields, presentation as wire};
use harness_ui::{Text, display::Display};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const FIRST: u32 = 1_500_000_000;
const LAST: u32 = 1_600_000_000;

pub(super) struct Entity {
    id: u32,
    hitbox: bool,
    profile: Option<uuid::Uuid>,
    position: [f64; 3],
    next_click: Instant,
}

impl Entity {
    async fn remove(self, client: &mut crate::protocol::client::ClientLink) -> Result<()> {
        client.send(&wire::destroy(self.id, self.hitbox)).await?;
        if let Some(profile) = self.profile {
            client.send(&wire::remove_profile(profile)).await?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Scene {
    displays: HashMap<(String, String), Entity>,
    next_id: u32,
    sidebar: Option<(String, usize)>,
}

impl Session {
    pub(super) async fn show_display(&mut self, owner: String, request: &Display) -> Result<()> {
        let scene = &mut self.ui.scene;
        let key = (owner, request.id.clone());
        if scene.displays.len() >= 64 && !scene.displays.contains_key(&key) {
            return Ok(());
        }
        let id = FIRST + scene.next_id;
        if id >= LAST {
            return Ok(());
        }
        let uuid = uuid::Uuid::new_v4();
        let packets = match wire::display(id, request, uuid) {
            Ok(packets) => packets,
            Err(error) => {
                eprintln!("Invalid display by {}: {error}", key.0);
                return Ok(());
            }
        };
        scene.next_id += 2;
        if let Some(old) = scene.displays.remove(&key) {
            old.remove(&mut self.client).await?;
        }
        for packet in packets {
            self.client.send(&packet).await?;
        }
        scene.displays.insert(
            key,
            Entity {
                id,
                profile: matches!(request.content, harness_ui::display::Content::Npc { .. })
                    .then_some(uuid),
                hitbox: request.hitbox.is_some()
                    && !matches!(request.content, harness_ui::display::Content::Npc { .. }),
                position: request.position,
                next_click: Instant::now(),
            },
        );
        Ok(())
    }

    pub(super) async fn hide_display(&mut self, owner: String, id: String) -> Result<()> {
        if let Some(old) = self.ui.scene.displays.remove(&(owner, id)) {
            old.remove(&mut self.client).await?;
        }
        Ok(())
    }

    pub(in crate::proxy) async fn entity_packet(&mut self, packet: &[u8]) -> Result<bool> {
        if packet[0] != 0x16 {
            return Ok(false);
        }
        let mut fields = Fields::new(&packet[1..]);
        let target = fields.int()? as u32;
        if !(FIRST..LAST).contains(&target) {
            return Ok(false);
        }
        let Some(((owner, id), entity)) = self.ui.scene.displays.iter_mut().find(|(_, entity)| {
            (entity.hitbox && target == entity.id + 1)
                || (entity.profile.is_some() && target == entity.id)
        }) else {
            return Ok(true);
        };
        let Some(position) = self.ui.position else {
            return Ok(true);
        };
        let distance = entity
            .position
            .iter()
            .zip(position)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>();
        if distance > 36.0 || entity.next_click > Instant::now() {
            return Ok(true);
        }
        let action = match fields.int()? {
            0 if fields.int()? == 0 => "right",
            1 => "left",
            _ => return Ok(true),
        };
        entity.next_click = Instant::now() + Duration::from_millis(150);
        let mut input =
            self.network
                .snapshot(&self.player, Event::DisplayClick, &self.backend.id, id);
        input.arguments = serde_json::json!({"action":action});
        let output = self
            .network
            .extensions
            .dispatch_for(input, Some(owner))
            .await;
        self.apply(output).await?;
        Ok(true)
    }

    pub(super) async fn sidebar(
        &mut self,
        owner: String,
        title: &Text,
        lines: &[Text],
    ) -> Result<()> {
        let sidebar = &mut self.ui.scene.sidebar;
        if sidebar.as_ref().is_some_and(|(name, _)| *name != owner) {
            return Ok(());
        }
        let packets = match wire::sidebar(title, lines, sidebar.as_ref().map(|(_, size)| *size)) {
            Ok(packets) => packets,
            Err(error) => {
                eprintln!("Invalid sidebar by {owner}: {error}");
                return Ok(());
            }
        };
        for packet in packets {
            self.client.send(&packet).await?;
        }
        *sidebar = Some((owner, lines.len()));
        Ok(())
    }

    pub(super) async fn clear_sidebar(&mut self, owner: &str) -> Result<()> {
        let sidebar = &mut self.ui.scene.sidebar;
        if sidebar.as_ref().is_some_and(|(name, _)| name == owner) {
            self.client.send(&wire::clear_sidebar()).await?;
            *sidebar = None;
        }
        Ok(())
    }

    pub(super) async fn clear_scene(&mut self) -> Result<()> {
        for (_, entity) in self.ui.scene.displays.drain() {
            entity.remove(&mut self.client).await?;
        }
        if self.ui.scene.sidebar.take().is_some() {
            self.client.send(&wire::clear_sidebar()).await?;
        }
        Ok(())
    }
}
