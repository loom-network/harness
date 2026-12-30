use super::Session;
use anyhow::Result;

impl Session {
    pub(in crate::proxy) async fn suspend_ui(&mut self) -> Result<()> {
        self.restore_editor().await?;
        self.close_native_dialog().await?;
        let form = self
            .ui
            .form
            .take()
            .filter(|state| state.form.resume_on_switch);
        self.reset_ui().await?;
        self.ui.resume = form;
        self.ui.position = None;
        Ok(())
    }

    pub(in crate::proxy) async fn resume_ui(&mut self) -> Result<()> {
        for (id, tile) in &self.ui.maps {
            if let Some(packet) = harness_protocol::presentation::map(*id, &tile.pixels, None) {
                self.client.send(&packet).await?;
            }
        }
        if let Some(form) = self.ui.resume.take() {
            self.ui.form = Some(form);
            self.show_field().await?;
        }
        Ok(())
    }
}
