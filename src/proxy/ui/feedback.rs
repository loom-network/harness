use super::Session;
use anyhow::Result;
use harness_extension_api::Tone;
use harness_ui::{Component, Effect, Text};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Feedback {
    last: Option<(Text, Instant)>,
}

impl Session {
    pub(in crate::proxy) async fn routing_reference(&mut self, trace: uuid::Uuid) -> Result<()> {
        self.notify(
            Tone::Info,
            "travel.reference",
            &[("trace", &trace.to_string())],
        )
        .await
    }

    pub(in crate::proxy) fn lang(&self, key: &str, values: &[(&str, &str)]) -> Text {
        self.network
            .config
            .lang
            .text(self.player.locale.as_deref(), key, values)
    }

    pub(in crate::proxy) async fn notify(
        &mut self,
        tone: Tone,
        key: &str,
        values: &[(&str, &str)],
    ) -> Result<()> {
        self.feedback(tone, self.lang(key, values)).await
    }

    pub(in crate::proxy) async fn feedback(&mut self, tone: Tone, text: Text) -> Result<()> {
        let now = Instant::now();
        let repeated = self
            .ui
            .feedback
            .last
            .as_ref()
            .is_some_and(|(previous, time)| {
                previous == &text && now.duration_since(*time) < Duration::from_secs(3)
            });
        let (key, color) = match tone {
            Tone::Info => ("style.info", "aqua"),
            Tone::Success => ("style.success", "green"),
            Tone::Warning => ("style.warning", "gold"),
            Tone::Error => ("style.error", "red"),
            Tone::Progress => ("style.progress", "aqua"),
        };
        let marker = Text::Rich(Box::new(Component {
            color: Some(color.into()),
            extra: vec![self.lang(key, &[])],
            ..Default::default()
        }));
        let body = Text::Rich(Box::new(Component {
            color: Some("gray".into()),
            extra: vec![marker, Text::Plain(" ".into()), text.clone()],
            ..Default::default()
        }));
        let effect = if repeated || tone == Tone::Progress {
            Effect::ActionBar { text: body }
        } else {
            Effect::Chat { text: body }
        };
        let packets = match harness_protocol::presentation::visual(&effect, false) {
            Ok(packets) => packets,
            Err(error) => {
                eprintln!("Invalid feedback: {error}");
                return Ok(());
            }
        };
        for packet in packets {
            self.client.send(&packet).await?;
        }
        if tone != Tone::Progress {
            self.ui.feedback.last = Some((text, now));
        }
        Ok(())
    }
}
