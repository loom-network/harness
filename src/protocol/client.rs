use crate::protocol::wire::{Link, Wire};
use anyhow::Result;
use harness_protocol::translation::{self, Entities, Flow, Phase, RecipeBook, Target};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClientProtocol {
    Java1211,
    Bridged(Target),
}

impl ClientProtocol {
    pub(crate) fn experimental(version: usize) -> Option<Self> {
        match version {
            771 => Some(Self::Bridged(Target::Java1216)),
            772 => Some(Self::Bridged(Target::Java1218)),
            _ => None,
        }
    }

    pub(crate) fn from_handshake(version: usize, experimental: &[usize]) -> Option<Self> {
        if version == 767 {
            return Some(Self::Java1211);
        }
        if experimental.contains(&version) {
            return Self::experimental(version);
        }
        None
    }

    pub(crate) fn version(self) -> u32 {
        match self {
            Self::Java1211 => 767,
            Self::Bridged(Target::Java1216) => 771,
            Self::Bridged(Target::Java1218) => 772,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Java1211 => "1.21.1",
            Self::Bridged(Target::Java1216) => "1.21.6",
            Self::Bridged(Target::Java1218) => "1.21.7–1.21.8",
        }
    }

    pub(crate) async fn login_success(self, wire: &mut Wire, frame: &[u8]) -> Result<()> {
        let Self::Bridged(target) = self else {
            return wire.send(frame).await;
        };
        let packet = target
            .translate(Phase::Login, Flow::Clientbound, frame)?
            .ok_or_else(|| anyhow::anyhow!("Missing translated login success"))?;
        wire.send(&packet).await
    }
}

pub(crate) enum ClientPacket {
    Game(Vec<u8>),
    Dialog(Vec<u8>),
    VirtualClick(Vec<u8>),
}

pub(crate) struct ClientLink {
    inner: Link,
    protocol: ClientProtocol,
    phase: Phase,
    recipes: RecipeBook,
    entities: Entities,
}

impl ClientLink {
    pub(crate) fn new(wire: Wire, protocol: ClientProtocol) -> Self {
        Self {
            inner: wire.into_link(),
            protocol,
            phase: Phase::Login,
            recipes: RecipeBook::default(),
            entities: Entities::default(),
        }
    }

    pub(crate) fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
        if matches!(phase, Phase::Configuration) {
            self.recipes = RecipeBook::default();
            self.entities = Entities::default();
        }
    }

    pub(crate) fn protocol(&self) -> u32 {
        self.protocol.version()
    }

    pub(crate) fn depth(&self) -> usize {
        self.inner.depth()
    }

    pub(crate) async fn send(&mut self, frame: &[u8]) -> Result<()> {
        let ClientProtocol::Bridged(target) = self.protocol else {
            return self.inner.send(frame).await;
        };
        if matches!(self.phase, Phase::Configuration) && frame == [3] {
            for registry in translation::supplemental_registries() {
                self.inner.send(registry).await?;
            }
        }
        if matches!(self.phase, Phase::Play) {
            if let Some(packet) = self.entities.clientbound(frame, target)? {
                return self.inner.send(&packet).await;
            }
            match frame.first() {
                Some(0x77) => {
                    self.inner
                        .send(&self.recipes.configure(&frame[1..], target)?)
                        .await?
                }
                Some(0x41) => {
                    for packet in self.recipes.update(&frame[1..])? {
                        self.inner.send(&packet).await?;
                    }
                }
                Some(0x37) => {
                    if let Some(packet) = self.recipes.response(&frame[1..])? {
                        self.inner.send(&packet).await?;
                    }
                }
                _ => return self.send_translated(frame, target).await,
            }
            return Ok(());
        }
        self.send_translated(frame, target).await
    }

    async fn send_translated(&mut self, frame: &[u8], target: Target) -> Result<()> {
        if let Some(packet) = target.translate(self.phase, Flow::Clientbound, frame)? {
            self.inner.send(&packet).await?;
        }
        Ok(())
    }

    pub(crate) async fn send_dialog(&mut self, frame: &[u8]) -> Result<()> {
        anyhow::ensure!(
            matches!(self.protocol, ClientProtocol::Bridged(_))
                && matches!(self.phase, Phase::Play),
            "Native dialogs require a compatible play connection"
        );
        self.inner.send(frame).await
    }

    pub(crate) async fn read(&mut self) -> Result<ClientPacket> {
        loop {
            let frame = self.inner.read().await?;
            let ClientProtocol::Bridged(target) = self.protocol else {
                return Ok(ClientPacket::Game(frame));
            };
            let (packet, body) = translation::identify(self.phase, Flow::Serverbound, &frame)?;
            if packet.name == "custom_click_action" {
                if matches!(self.phase, Phase::Play) {
                    return Ok(ClientPacket::Dialog(frame));
                }
                continue;
            }
            if packet.name == "window_click"
                && let Some(click) = translation::virtual_window_click(body)?
            {
                return Ok(ClientPacket::VirtualClick(click));
            }
            if matches!(packet.name, "craft_recipe_request" | "displayed_recipe") {
                return Ok(ClientPacket::Game(
                    self.recipes
                        .request(body, packet.name == "craft_recipe_request")?,
                ));
            }
            if packet.name == "player_input" {
                if let Some(frame) = self.entities.input(body)? {
                    return Ok(ClientPacket::Game(frame));
                }
                continue;
            }
            if let Some(packet) =
                target.translate_identified(self.phase, Flow::Serverbound, packet, body)?
            {
                return Ok(ClientPacket::Game(packet));
            }
        }
    }

    pub(crate) async fn read_game(&mut self) -> Result<Vec<u8>> {
        loop {
            if let ClientPacket::Game(frame) = self.read().await? {
                return Ok(frame);
            }
        }
    }
}
