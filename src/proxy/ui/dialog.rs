use super::Session;
use anyhow::Result;
use harness_protocol::presentation::{clear_dialog, dialog, dialog_response};
use std::time::Instant;
use uuid::Uuid;

impl Session {
    pub(super) async fn show_native_dialog(&mut self) -> Result<bool> {
        let Some(state) = self.ui.form.as_mut() else {
            return Ok(false);
        };
        if !state.values.is_empty() || state.native.is_some() {
            return Ok(state.native.is_some());
        }
        let token = Uuid::new_v4();
        let Some(frame) = dialog(self.client.protocol(), &state.form, token)? else {
            return Ok(false);
        };
        self.client.send_dialog(&frame).await?;
        state.native = Some(token);
        Ok(true)
    }

    pub(super) async fn close_native_dialog(&mut self) -> Result<()> {
        if self
            .ui
            .form
            .as_mut()
            .and_then(|state| state.native.take())
            .is_some()
            && let Some(frame) = clear_dialog(self.client.protocol())
        {
            self.client.send_dialog(&frame).await?;
        }
        Ok(())
    }

    pub(in crate::proxy) async fn native_dialog_reply(&mut self, frame: &[u8]) -> Result<()> {
        let Some(state) = self.ui.form.as_mut() else {
            return Ok(());
        };
        let Some(token) = state.native else {
            return Ok(());
        };
        if Instant::now() >= state.deadline {
            return self.finish_form(Some("timeout")).await;
        }
        match dialog_response(self.client.protocol(), &state.form, token, frame) {
            Ok(Some(values)) => {
                state.native = None;
                state.values = values;
                self.finish_form(None).await
            }
            Ok(None) => {
                state.native = None;
                self.finish_form(Some("cancelled")).await
            }
            Err(_) => Ok(()),
        }
    }
}
