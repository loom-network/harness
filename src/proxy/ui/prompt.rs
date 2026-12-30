use super::Session;
use anyhow::Result;
use harness_protocol::presentation::{self as wire, slot};
use harness_ui::{Action, Button, Component, Effect, Item, Menu, Text};
use uuid::Uuid;

pub(super) fn choices(label: &Text, options: &[String], token: Uuid) -> Result<Vec<u8>> {
    let mut extra = vec![label.clone()];
    for (index, option) in options.iter().enumerate() {
        extra.push(Text::Rich(Box::new(Component {
            text: format!(" [{option}]"),
            color: Some("aqua".into()),
            click: Some(Action {
                action: "run_command".into(),
                value: format!("/harness_choice {token} {index}"),
            }),
            ..Default::default()
        })));
    }
    let text = Text::Rich(Box::new(Component {
        extra,
        ..Default::default()
    }));
    Ok(wire::visual(&Effect::Chat { text }, false)?.remove(0))
}

impl Session {
    pub(super) async fn show_anvil(&mut self, owner: String, title: Text) -> Result<()> {
        self.close_menu().await?;
        let mut edit = Item::named("paper", String::new());
        edit.name = Some(self.lang("form.edit", &[]));
        let mut submit = Item::named("paper", String::new());
        submit.name = Some(self.lang("form.submit", &[]));
        self.show_menu(
            owner,
            &Menu {
                id: "anvil".into(),
                title,
                rows: 1,
                filler: None,
                border: None,
                back: None,
                buttons: vec![
                    Button {
                        slot: 0,
                        item: edit,
                        action: String::new(),
                        disabled: true,
                        cooldown_ms: 0,
                    },
                    Button {
                        slot: 2,
                        item: submit,
                        action: "submit".into(),
                        disabled: false,
                        cooldown_ms: 0,
                    },
                ],
            },
        )
        .await
    }

    pub(super) async fn rename_item(&mut self, packet: &[u8]) -> Result<()> {
        let Some(value) = self.ui.form.as_mut().and_then(|form| form.anvil.as_mut()) else {
            return Ok(());
        };
        let Some(window) = &mut self.ui.window else {
            return Ok(());
        };
        let name = crate::protocol::packet::Fields::new(&packet[1..]).string(200)?;
        if name.chars().count() > 50 || name.chars().any(char::is_control) {
            return Ok(());
        }
        *value = name.into();
        let item = slot(&Item::named("paper", value.clone()))?;
        window.revision = (window.revision + 1) & 32767;
        window.grid.slots[2] = item;
        self.client
            .send(&wire::update(
                window.id,
                window.revision,
                2,
                &window.grid.slots[2],
            ))
            .await
    }
}
