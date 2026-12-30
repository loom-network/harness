use super::Session;
use anyhow::Result;
use harness_ui::{Action, Component, Effect, Text};

impl Session {
    pub(super) async fn help_click(&mut self, action: &str) -> Result<()> {
        if let Some(name) = action.strip_prefix("root:") {
            self.ui.help.root_page = self.ui.help.page;
            self.ui.help.selected = Some(name.into());
            self.ui.help.page = 0;
        } else if let Some(index) = action
            .strip_prefix("usage:")
            .and_then(|s| s.parse::<usize>().ok())
        {
            let entries = self.filtered();
            if let Some(usage) = entries
                .iter()
                .find(|entry| Some(&entry.name) == self.ui.help.selected.as_ref())
                .and_then(|entry| {
                    entry
                        .usages
                        .iter()
                        .find(|usage| self.ui.help.choices.get(index) == Some(&usage.syntax))
                })
            {
                return self
                    .insert_help(
                        self.lang("help.usage", &[("syntax", &usage.syntax)]),
                        &usage.suggestion,
                    )
                    .await;
            }
        } else {
            match action {
                "next" => self.ui.help.page += 1,
                "previous" => self.ui.help.page = self.ui.help.page.saturating_sub(1),
                "back" => {
                    self.ui.help.selected = None;
                    self.ui.help.page = self.ui.help.root_page;
                }
                "search" => {
                    return self
                        .insert_help(self.lang("help.search_hint", &[]), "/help ")
                        .await;
                }
                "close" => return self.close_menu().await,
                tab => return self.open_help(tab.into()).await,
            }
        }
        self.render_help().await
    }

    async fn insert_help(&mut self, label: Text, suggestion: &str) -> Result<()> {
        self.close_menu().await?;
        let text = Text::Rich(Box::new(Component {
            extra: vec![label],
            hover: Some(self.lang("help.insert", &[])),
            click: Some(Action {
                action: "suggest_command".into(),
                value: suggestion.into(),
            }),
            ..Default::default()
        }));
        for packet in harness_protocol::presentation::visual(&Effect::Chat { text }, false)? {
            self.client.send(&packet).await?;
        }
        Ok(())
    }
}
