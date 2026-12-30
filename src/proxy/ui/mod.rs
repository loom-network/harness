mod backend;
mod continuity;
mod dialog;
mod displays;
mod editors;
mod feedback;
mod form;
mod help;
mod help_click;
mod maps;
mod packs;
mod prompt;
mod relay;
mod teams;
mod timers;
mod validation;
mod virtual_editor;
mod window;

use super::session::Session;
use anyhow::Result;
use harness_extension_api::{Output, Presentation};
use harness_protocol::presentation as wire;
use harness_ui::Effect;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Default)]
pub struct Ui {
    depth: u8,
    feedback: feedback::Feedback,
    help: help::View,
    resume: Option<form::Active>,
    pub(super) health: HashMap<String, (bool, u32, u32, u32)>,
    pub(super) permissions: std::collections::BTreeSet<String>,
    pub(super) timers: timers::Timers,
    teams: HashMap<String, String>,
    scene: displays::Scene,
    maps: HashMap<u32, maps::Tile>,
    packs: HashMap<Uuid, packs::Active>,
    window: Option<window::Window>,
    next_id: u8,
    bars: HashMap<Uuid, String>,
    backend_window: Option<u8>,
    position: Option<[f64; 3]>,
    form: Option<form::Active>,
}

impl Session {
    pub(super) async fn apply(&mut self, output: Output) -> Result<()> {
        if self.ui.depth >= 4 {
            eprintln!("Addon callback limit reached");
            return Ok(());
        }
        self.ui.depth += 1;
        let result = self.apply_inner(output).await;
        self.ui.depth -= 1;
        result
    }

    async fn apply_inner(&mut self, output: Output) -> Result<()> {
        if let Some(reason) = output.deny
            && !reason.is_empty()
        {
            return self
                .feedback(
                    harness_extension_api::Tone::Error,
                    harness_ui::Text::Plain(reason),
                )
                .await;
        }
        if let Some(text) = output.notice {
            let tone = output.tone.unwrap_or(match output.result {
                Some(0) => harness_extension_api::Tone::Error,
                _ => harness_extension_api::Tone::Info,
            });
            self.feedback(tone, text).await?;
        }
        self.messages(output.messages, output.deliveries).await?;
        for presentation in output.presentation {
            self.present(presentation).await?;
        }
        self.ui.timers.install(output.scheduled);
        for (owner, publication) in output.publications {
            let input = self.network.snapshot(
                &self.player,
                harness_extension_api::Event::Channel,
                &self.backend.id,
                &publication.topic,
            );
            for result in self
                .network
                .extensions
                .publish(input, &owner, publication)
                .await
            {
                Box::pin(self.apply(result)).await?;
            }
        }
        for (owner, request) in output.http_requests {
            self.http_request(&owner, request).await?;
        }
        for (owner, request) in output.world_requests {
            self.world_request(&owner, request).await?;
        }
        for (owner, call) in output.invocations {
            let input = self.network.snapshot(
                &self.player,
                harness_extension_api::Event::Service,
                &self.backend.id,
                &call.method,
            );
            let result = self.network.extensions.invoke(input, &owner, call).await;
            Box::pin(self.apply(result)).await?;
        }
        for (owner, mut request) in output.outgoing {
            let input = self.network.snapshot(
                &self.player,
                harness_extension_api::Event::Presence,
                &self.backend.id,
                "",
            );
            let presence = self.network.extensions.presence(&input).await;
            if request.audience.party {
                let players = request
                    .audience
                    .players
                    .get_or_insert_with(|| presence.party.clone());
                players.retain(|id| presence.party.contains(id));
            }
            if let Some(visible) = presence.visible {
                let players = request
                    .audience
                    .players
                    .get_or_insert_with(|| visible.iter().copied().collect());
                players.retain(|id| visible.contains(id));
            }
            let receipt = request.receipt;
            let remote = self.relay(&owner, &request).await;
            let queued = remote
                + self
                    .runtime
                    .audience
                    .publish(&self.network, &owner, request);
            if let Some(id) = receipt {
                let result = self
                    .network
                    .owned_event(
                        &self.player,
                        &self.backend.id,
                        &owner,
                        harness_extension_api::Event::BroadcastReceipt,
                        &format!("{id} {queued}"),
                    )
                    .await;
                Box::pin(self.apply(result)).await?;
            }
        }
        if let Some(route) = output.route {
            Box::pin(self.switch(&route, false)).await?;
        }
        Ok(())
    }

    pub(super) async fn present(&mut self, request: Presentation) -> Result<()> {
        let owner = request.owner;
        let mut effect = request.effect;
        let mut existing = false;
        match &mut effect {
            Effect::Team { team } => return self.team(owner, team).await,
            Effect::RemoveTeam { id } => return self.remove_team(&owner, id).await,
            Effect::ScreenEffect {
                name,
                duration,
                amplifier,
            } => {
                let Ok(effect) = harness_protocol::registry::effect(name) else {
                    return Ok(());
                };
                let mut packet = vec![if *duration == 0 { 0x43 } else { 0x76 }];
                let varint = harness_protocol::packet::varint;
                varint(self.backend.entity as usize, &mut packet);
                varint(effect, &mut packet);
                if *duration > 0 {
                    varint((*amplifier).into(), &mut packet);
                    varint((*duration).into(), &mut packet);
                    packet.push(0);
                }
                return self.client.send(&packet).await;
            }
            Effect::Display { display } => return self.show_display(owner, display).await,
            Effect::HideDisplay { id } => return self.hide_display(owner, id.clone()).await,
            Effect::Sidebar { title, lines } => return self.sidebar(owner, title, lines).await,
            Effect::ClearSidebar => return self.clear_sidebar(&owner).await,
            Effect::Map { image } => {
                return self.map_image(owner, request.assets, image.clone()).await;
            }
            Effect::Pack { pack } => {
                if pack.url.starts_with("asset:") {
                    let Some(root) = request.assets else {
                        return Ok(());
                    };
                    if let Err(error) = self.network.publish_pack(&root, pack).await {
                        eprintln!("Cannot serve pack for {owner}: {error}");
                        return Ok(());
                    }
                }
                return self.offer_pack(owner, pack.clone()).await;
            }
            Effect::RemovePack { id } => return self.remove_ui_pack(&owner, *id).await,
            Effect::Form { form } => return self.open_form(owner, form.clone()).await,
            Effect::CancelForm => {
                if self.ui.form.as_ref().is_some_and(|f| f.owner == owner) {
                    self.finish_form(Some("cancelled")).await?;
                }
                return Ok(());
            }
            Effect::Menu { menu } => return self.show_menu(owner, menu).await,
            Effect::Close => {
                if self.ui.window.as_ref().is_some_and(|w| w.owner == owner) {
                    self.close_menu().await?;
                }
                return Ok(());
            }
            Effect::BossBar { id, .. } => {
                if let Some(current) = self.ui.bars.get(id) {
                    if current != &owner {
                        return Ok(());
                    }
                    existing = true;
                } else if self.ui.bars.len() >= 32 {
                    return Ok(());
                }
            }
            Effect::RemoveBossBar { id } if self.ui.bars.get(id) != Some(&owner) => return Ok(()),
            Effect::Sound { position, .. } if position.is_none() => {
                *position = self.ui.position;
                if position.is_none() {
                    return Ok(());
                }
            }
            _ => {}
        }
        match wire::visual(&effect, existing) {
            Ok(packets) => {
                for packet in packets {
                    self.client.send(&packet).await?;
                }
            }
            Err(error) => {
                eprintln!("Invalid presentation by {owner}: {error}");
                return Ok(());
            }
        }
        match effect {
            Effect::BossBar { id, .. } => {
                self.ui.bars.insert(id, owner);
            }
            Effect::RemoveBossBar { id } => {
                self.ui.bars.remove(&id);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) async fn reset_ui(&mut self) -> Result<()> {
        self.restore_editor().await?;
        self.close_native_dialog().await?;
        self.ui.form = None;
        self.ui.resume = None;
        self.clear_scene().await?;
        for (id, _) in self.ui.teams.drain() {
            self.client.send(&wire::remove_team(&id)).await?;
        }
        self.close_menu().await?;
        for (id, _) in self.ui.bars.drain() {
            let mut packet = vec![0x0a];
            packet.extend_from_slice(id.as_bytes());
            packet.push(1);
            self.client.send(&packet).await?;
        }
        self.ui.backend_window = None;
        Ok(())
    }
}
