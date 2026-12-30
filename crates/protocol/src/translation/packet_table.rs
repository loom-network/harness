use super::{Flow, Packet, Phase};
use crate::packet::Fields;
use anyhow::{Context, Result};

type Directions = [&'static [Packet]; 2];

pub(super) struct Tables {
    pub login: Directions,
    pub configuration: Directions,
    pub play: Directions,
}

impl Tables {
    pub(super) fn identify<'a>(
        &self,
        phase: Phase,
        flow: Flow,
        frame: &'a [u8],
    ) -> Result<(Packet, &'a [u8])> {
        let mut fields = Fields::new(frame);
        let id = fields.int()?;
        let directions = match phase {
            Phase::Login => self.login,
            Phase::Configuration => self.configuration,
            Phase::Play => self.play,
        };
        let table = directions[usize::from(matches!(flow, Flow::Serverbound))];
        let &packet = table
            .get(id)
            .with_context(|| format!("Unknown {phase:?} {flow:?} packet {id:#x}"))?;
        Ok((packet, fields.rest()))
    }
}
