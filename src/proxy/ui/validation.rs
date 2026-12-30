use super::Session;
use anyhow::Result;
use harness_extension_api::Tone;
use harness_ui::form::Input;

impl Session {
    pub(super) async fn invalid_field(&mut self, field: &Input) -> Result<()> {
        let text = match field {
            Input::Text { min, max }
            | Input::Anvil { min, max }
            | Input::Book { min, max }
            | Input::Sign { min, max } => self.lang(
                "form.length",
                &[("min", &min.to_string()), ("max", &max.to_string())],
            ),
            Input::Slider { step, .. } => self.lang("form.step", &[("step", &step.to_string())]),
            Input::Number { min, max } => self.lang(
                "form.range",
                &[("min", &min.to_string()), ("max", &max.to_string())],
            ),
            _ => self.lang("form.invalid", &[]),
        };
        self.feedback(Tone::Warning, text).await
    }
}
