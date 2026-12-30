use crate::protocol::client::{ClientLink, ClientPacket};
use crate::protocol::configuration::{Backend, channels};
use crate::protocol::packet::{command, disconnect};
use crate::routing::backend::Player;
use crate::routing::control::Network;
use crate::routing::runtime::Runtime;

use anyhow::Result;
use std::time::{Duration, Instant};

pub struct Session {
    pub runtime: Runtime,
    pub network: Network,
    pub client: ClientLink,
    pub player: Player,
    pub backend: Backend,
    pub last_move: Instant,
    pub recover_on_reconnect: bool,
    pub(super) waiting: Option<super::waiting::WaitingRoute>,
    pub shutdown: tokio::sync::watch::Receiver<bool>,
    pub backend_tree: Option<Vec<u8>>,
    pub suggestions: super::suggestions::Pending,
    pub ui: super::ui::Ui,
}

enum Event {
    Delivery(Box<crate::routing::audience::Delivery>),
    Client(ClientPacket),
    Backend(Vec<u8>),
    Lost,
    Check,
    Timer,
}

impl Session {
    pub async fn run(&mut self, joined: harness_extension_api::Output) -> Result<()> {
        let mut inbox = self.runtime.audience.register(self.player.profile.player);
        self.ui.permissions = self
            .network
            .permissions(self.player.profile.player, &self.backend.id);
        self.notify(
            harness_extension_api::Tone::Success,
            "travel.connected",
            &[("server", &self.backend.id.clone())],
        )
        .await?;
        self.notify_waiting_position().await?;
        self.apply(joined).await?;
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            self.network.telemetry.queue(
                self.player.profile.player,
                self.client.depth() + self.backend.link.depth(),
            );
            let event = tokio::select! {
                _ = self.shutdown.changed() => {
                    return self.client.send(&disconnect(0x1d, &self.network.config.lang.raw(self.player.locale.as_deref(), "login.shutdown", &[]))).await;
                }
                Some(delivery) = inbox.receiver.recv() => Event::Delivery(Box::new(delivery)),
                packet = self.client.read() => Event::Client(packet?),
                packet = self.backend.link.read() => match packet {
                    Ok(packet) => Event::Backend(packet),
                    Err(_) => Event::Lost,
                },
                _ = interval.tick() => Event::Check,
                _ = self.ui.timers.wait() => Event::Timer,
            };
            match event {
                Event::Delivery(delivery) => {
                    self.refresh();
                    if delivery.revision == self.network.revision
                        && self.network.matches(
                            &delivery.audience,
                            self.player.profile.player,
                            &self.backend.id,
                        )
                    {
                        self.present(delivery.presentation).await?;
                    }
                }
                Event::Client(ClientPacket::Dialog(packet)) => {
                    self.native_dialog_reply(&packet).await?
                }
                Event::Client(ClientPacket::VirtualClick(packet)) => {
                    self.menu_packet(&packet).await?;
                }
                Event::Client(ClientPacket::UnsupportedCreativeStack) => {
                    let refresh = harness_protocol::translation::player_inventory_resync();
                    if self.backend.link.send(&refresh).await.is_err() {
                        self.recover(true).await?;
                    }
                    self.notify(
                        harness_extension_api::Tone::Warning,
                        "inventory.creative_unsupported",
                        &[],
                    )
                    .await?;
                }
                Event::Client(ClientPacket::Game(packet)) => {
                    self.client_position(&packet);
                    if Self::reserved_channel(&packet)? || self.pack_packet(&packet).await? {
                        continue;
                    }
                    if self.form_packet(&packet).await? {
                        self.consumed_chat(&packet).await?;
                        continue;
                    }
                    if self.menu_packet(&packet).await? || self.entity_packet(&packet).await? {
                        continue;
                    }
                    if packet[0] == 0x0a {
                        self.player.update_settings(&packet)?;
                        self.network.telemetry.connect(&self.player, &self.backend);
                    }
                    if self.player.muted && packet[0] == 6 {
                        self.consumed_chat(&packet).await?;
                        self.notify(harness_extension_api::Tone::Warning, "command.muted", &[])
                            .await?;
                        continue;
                    }
                    if packet[0] == 0x0b || command(&packet)?.is_some() {
                        self.network.refresh_permissions(&self.backend).await;
                    }
                    if packet[0] == 0x0b && self.suggest(&packet).await? {
                        continue;
                    }
                    if packet[0] == 0x12 {
                        channels(&mut self.player, &packet)?;
                    }
                    if self.intercept(&packet).await? {
                        self.consumed_chat(&packet).await?;
                        continue;
                    }
                    if let Some(command) = command(&packet)?
                        && self.command(command).await?.is_some()
                    {
                        self.consumed_chat(&packet).await?;
                        continue;
                    }
                    if self.backend.link.send(&packet).await.is_err() {
                        self.recover(true).await?;
                    }
                }
                Event::Backend(packet) if packet[0] == 0x1d => {
                    self.network
                        .event(
                            &self.player,
                            harness_extension_api::Event::Kick,
                            &self.backend.id,
                            "",
                        )
                        .await;
                    // Preserve deliberate kicks, including bans and whitelist changes.
                    return self.client.send(&packet).await;
                }
                Event::Backend(packet) if packet[0] == 0x11 => {
                    self.network.refresh_permissions(&self.backend).await;
                    self.backend_tree = Some(packet.clone());
                    let combined = harness_commands::merge(
                        &packet,
                        &self.network.commands,
                        &self.network.context(self.player.profile.player),
                    )?;
                    self.client.send(&combined).await?;
                }
                Event::Backend(packet) if packet[0] == 0x10 => {
                    let response = self.merge_suggestions(packet)?;
                    self.client.send(&response).await?;
                }
                Event::Backend(packet) => {
                    self.backend_ui(&packet).await?;
                    self.client.send(&packet).await?;
                }
                Event::Lost => self.recover(true).await?,
                Event::Check => self.check().await?,
                Event::Timer => self.run_timer().await?,
            }
        }
    }

    pub(super) fn refresh(&mut self) {
        let current = self.runtime.snapshot();
        if self.network.revision != current.revision
            && self.network.same_backend(&current, &self.backend.id)
        {
            self.network = current;
        }
    }
}
