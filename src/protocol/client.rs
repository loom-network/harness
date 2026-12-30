use crate::protocol::wire::{Link, Wire};
use anyhow::Result;
use harness_protocol::translation::{
    self, ClientboundState, Entities, Flow, Phase, RecipeBook, Target,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClientProtocol {
    Java1211,
    Bridged(Target),
}

impl ClientProtocol {
    pub(crate) fn experimental(version: usize) -> Option<Self> {
        match version {
            768 => Some(Self::Bridged(Target::Java1213)),
            769 => Some(Self::Bridged(Target::Java1214)),
            770 => Some(Self::Bridged(Target::Java1215)),
            771 => Some(Self::Bridged(Target::Java1216)),
            772 => Some(Self::Bridged(Target::Java1218)),
            773 => Some(Self::Bridged(Target::Java1219)),
            774 => Some(Self::Bridged(Target::Java12111)),
            775 => Some(Self::Bridged(Target::Java261)),
            776 => Some(Self::Bridged(Target::Java262)),
            777 => Some(Self::Bridged(Target::Java263)),
            778 => Some(Self::Bridged(Target::Java264)),
            779 => Some(Self::Bridged(Target::Java2641)),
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
            Self::Bridged(Target::Java1213) => 768,
            Self::Bridged(Target::Java1214) => 769,
            Self::Bridged(Target::Java1215) => 770,
            Self::Bridged(Target::Java1216) => 771,
            Self::Bridged(Target::Java1218) => 772,
            Self::Bridged(Target::Java1219) => 773,
            Self::Bridged(Target::Java12111) => 774,
            Self::Bridged(Target::Java261) => 775,
            Self::Bridged(Target::Java262) => 776,
            Self::Bridged(Target::Java263) => 777,
            Self::Bridged(Target::Java264) => 778,
            Self::Bridged(Target::Java2641) => 779,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Java1211 => "1.21.1",
            Self::Bridged(Target::Java1213) => "1.21.2–1.21.3",
            Self::Bridged(Target::Java1214) => "1.21.4",
            Self::Bridged(Target::Java1215) => "1.21.5",
            Self::Bridged(Target::Java1216) => "1.21.6",
            Self::Bridged(Target::Java1218) => "1.21.7–1.21.8",
            Self::Bridged(Target::Java1219) => "1.21.9–1.21.10",
            Self::Bridged(Target::Java12111) => "1.21.11",
            Self::Bridged(Target::Java261) => "26.1–26.1.2",
            Self::Bridged(Target::Java262) => "26.2",
            Self::Bridged(Target::Java263) => "26.3",
            Self::Bridged(Target::Java264) => "26.4",
            Self::Bridged(Target::Java2641) => "26.4.1",
        }
    }

    pub(crate) async fn login_success(self, wire: &mut Wire, frame: &[u8]) -> Result<()> {
        let Self::Bridged(target) = self else {
            return wire.send(frame).await;
        };
        let packet = target
            .translate(Phase::Login, Flow::Clientbound, frame)?
            .ok_or_else(|| anyhow::anyhow!("Missing translated login success"))?;
        let packet =
            ClientboundState::new(wire.is_encrypted()).publish(target, Phase::Login, &packet)?;
        wire.send(&packet).await
    }
}

pub(crate) enum ClientPacket {
    Game(Vec<u8>),
    Dialog(Vec<u8>),
    VirtualClick(Vec<u8>),
    UnsupportedCreativeStack,
}

pub(crate) struct ClientLink {
    inner: Link,
    protocol: ClientProtocol,
    phase: Phase,
    recipes: RecipeBook,
    entities: Entities,
    front: ClientboundState,
}

impl ClientLink {
    pub(crate) fn new(wire: Wire, protocol: ClientProtocol) -> Self {
        let front = ClientboundState::new(wire.is_encrypted());
        Self {
            inner: wire.into_link(),
            protocol,
            phase: Phase::Login,
            recipes: RecipeBook::default(),
            entities: Entities::default(),
            front,
        }
    }

    pub(crate) fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
        if matches!(phase, Phase::Configuration) {
            self.recipes = RecipeBook::default();
            self.entities = Entities::default();
            self.front.reset_world();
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
            for registry in translation::supplemental_registries(target) {
                self.send_front(registry, target).await?;
            }
            for registry in target.additional_registries() {
                self.send_front(registry, target).await?;
            }
        }
        if matches!(self.phase, Phase::Play) {
            if let Some(packet) = self.entities.clientbound(frame, target)? {
                return self.send_front(&packet, target).await;
            }
            match frame.first() {
                Some(0x77) => {
                    let packet = self.recipes.configure(&frame[1..], target)?;
                    self.send_front(&packet, target).await?;
                }
                Some(0x41) => {
                    for packet in self.recipes.update(&frame[1..])? {
                        self.send_front(&packet, target).await?;
                    }
                }
                Some(0x37) => {
                    if let Some(packet) = self.recipes.response(&frame[1..])? {
                        self.send_front(&packet, target).await?;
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
            self.send_front(&packet, target).await?;
        }
        Ok(())
    }

    async fn send_front(&mut self, frame: &[u8], target: Target) -> Result<()> {
        let frame = self.front.publish(target, self.phase, frame)?;
        self.inner.send(&frame).await
    }

    pub(crate) async fn send_dialog(&mut self, frame: &[u8]) -> Result<()> {
        let ClientProtocol::Bridged(target) = self.protocol else {
            anyhow::bail!("Native dialogs require a translated connection");
        };
        anyhow::ensure!(
            matches!(self.phase, Phase::Play),
            "Expected a play connection"
        );
        self.send_front(frame, target).await
    }

    pub(crate) async fn read(&mut self) -> Result<ClientPacket> {
        loop {
            let frame = self.inner.read().await?;
            let ClientProtocol::Bridged(target) = self.protocol else {
                return Ok(ClientPacket::Game(frame));
            };
            if let Some(packet) = target.read_legacy_packet(self.phase, &frame)? {
                return Ok(ClientPacket::Game(packet));
            }
            let Some(frame) = target.read_front(self.phase, frame, self.entities.sneaking())?
            else {
                continue;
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
                if target >= Target::Java1216
                    && let Some(frame) = self.entities.input(body)?
                {
                    return Ok(ClientPacket::Game(frame));
                }
                continue;
            }
            if let Some(packet) =
                target.translate_identified(self.phase, Flow::Serverbound, packet, body)?
            {
                return Ok(ClientPacket::Game(packet));
            }
            if packet.name == "set_creative_slot" {
                return Ok(ClientPacket::UnsupportedCreativeStack);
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
