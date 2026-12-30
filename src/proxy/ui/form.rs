use crate::protocol::packet::Fields;
use crate::proxy::session::Session;
use anyhow::Result;
use harness_extension_api::Tone;
use harness_ui::{
    Button, Click, Effect, Interaction, Item, Menu,
    form::{Form, Input, Submission, Values},
};
use std::time::{Duration, Instant};

pub(super) struct Active {
    pub owner: String,
    pub(super) form: Form,
    pub(super) values: Values,
    pub(super) sign: Option<[u8; 9]>,
    pub(super) virtual_sign: Option<super::virtual_editor::Sign>,
    pub(super) book_slot: Option<u8>,
    pub(super) deadline: Instant,
    previous: Option<Menu>,
    chat: bool,
    pub anvil: Option<String>,
    choices: Option<uuid::Uuid>,
    pub(super) native: Option<uuid::Uuid>,
}

impl Session {
    pub(super) async fn open_form(&mut self, owner: String, form: Form) -> Result<()> {
        if let Err(error) = form.validate() {
            eprintln!("Invalid form by {owner}: {error}");
            return Ok(());
        }
        self.restore_editor().await?;
        self.close_native_dialog().await?;
        let previous = self
            .ui
            .window
            .as_ref()
            .filter(|window| form.return_to_menu && window.owner == owner)
            .map(|window| window.menu.clone());
        self.close_menu().await?;
        self.ui.form = Some(Active {
            previous,
            sign: None,
            virtual_sign: None,
            book_slot: None,
            owner,
            deadline: Instant::now() + Duration::from_millis(form.timeout_ms.into()),
            form,
            values: Values::new(),
            chat: false,
            anvil: None,
            choices: None,
            native: None,
        });
        self.show_field().await
    }

    pub(in crate::proxy) async fn check_form(&mut self) -> Result<()> {
        if self
            .ui
            .form
            .as_ref()
            .is_some_and(|state| Instant::now() >= state.deadline)
        {
            self.finish_form(Some("timeout")).await?;
        }
        Ok(())
    }

    pub(in crate::proxy) async fn form_packet(&mut self, packet: &[u8]) -> Result<bool> {
        if self.editor_packet(packet).await? {
            return Ok(true);
        }
        if let Some(command) = crate::protocol::packet::command(packet)?
            && let Some(choice) = command.strip_prefix("harness_choice ")
        {
            let Some((token, selection)) = choice.split_once(' ') else {
                return Ok(true);
            };
            if let Some(state) = &self.ui.form
                && state.choices.is_some_and(|id| id.to_string() == token)
                && let Some(field) = state.form.next(&state.values)
                && let Input::Clickable { options } = &field.input
                && let Some(value) = selection
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| options.get(index))
            {
                let selected = value.clone();
                self.answer_form(&selected).await?;
            }
            return Ok(true);
        }
        if !self.ui.form.as_ref().is_some_and(|form| form.chat) || packet[0] != 6 {
            return Ok(false);
        }
        let input = Fields::new(&packet[1..]).string(1024)?;
        if input.eq_ignore_ascii_case("cancel") {
            self.finish_form(Some("cancelled")).await?;
        } else {
            self.answer_form(input).await?;
        }
        Ok(true)
    }

    pub(super) async fn answer_form(&mut self, input: &str) -> Result<()> {
        let Some(state) = &mut self.ui.form else {
            return Ok(());
        };
        if Instant::now() >= state.deadline {
            return self.finish_form(Some("timeout")).await;
        }
        let Some(field) = state.form.next(&state.values) else {
            return Ok(());
        };
        match field.input.parse(input) {
            Ok(value) => {
                state.values.insert(field.name.clone(), value);
            }
            Err(_) => {
                let field = field.input.clone();
                return self.invalid_field(&field).await;
            }
        }
        self.show_field().await
    }

    pub(super) async fn show_field(&mut self) -> Result<()> {
        self.restore_editor().await?;
        if self.show_native_dialog().await? {
            return Ok(());
        }
        let options = [self.lang("form.yes", &[]), self.lang("form.no", &[])];
        let Some(state) = &mut self.ui.form else {
            return Ok(());
        };
        let Some(field) = state.form.next(&state.values) else {
            return self.finish_form(None).await;
        };
        state.choices = None;
        state.sign = None;
        state.anvil = None;
        state.chat = false;
        if matches!(field.input, Input::Sign { .. } | Input::Book { .. }) {
            let instructions = if matches!(field.input, Input::Sign { .. }) {
                "form.sign"
            } else {
                "form.book"
            };
            let label = field.label.clone();
            let input = field.input.clone();
            self.close_menu().await?;
            for packet in
                harness_protocol::presentation::visual(&Effect::Chat { text: label }, false)?
            {
                self.client.send(&packet).await?;
            }
            if let Err(error) = self.virtual_editor(&input).await {
                eprintln!("Editor unavailable: {error}");
                return self.finish_form(Some("unavailable")).await;
            }
            return self.notify(Tone::Info, instructions, &[]).await;
        }
        if let Input::Clickable { options } = &field.input {
            let token = uuid::Uuid::new_v4();
            state.choices = Some(token);
            let packet = super::prompt::choices(&field.label, options, token)?;
            self.close_menu().await?;
            return self.client.send(&packet).await;
        }
        if matches!(field.input, Input::Anvil { .. }) {
            state.anvil = Some(String::new());
            let owner = state.owner.clone();
            let title = field.label.clone();
            return self.show_anvil(owner, title).await;
        }
        let choices = match &field.input {
            Input::Choice { options } | Input::Dropdown { options } => options.clone(),
            Input::Toggle => vec!["yes".into(), "no".into()],
            _ => Vec::new(),
        };
        state.chat = choices.is_empty();
        if state.chat {
            let label = field.label.clone();
            self.close_menu().await?;
            self.feedback(
                Tone::Info,
                harness_ui::Text::Rich(Box::new(harness_ui::Component {
                    extra: vec![
                        label,
                        harness_ui::Text::Plain("  ".into()),
                        self.lang("form.prompt", &[]),
                    ],
                    ..Default::default()
                })),
            )
            .await?;
        } else {
            let owner = state.owner.clone();
            let menu = Menu {
                id: format!("field:{}", field.name),
                title: field.label.clone(),
                rows: choices.len().div_ceil(9) as u8,
                filler: None,
                border: None,
                back: None,
                buttons: choices
                    .into_iter()
                    .enumerate()
                    .map(|(index, option)| Button {
                        slot: index as u8,
                        item: {
                            let mut item = Item::named(
                                if matches!(field.input, Input::Toggle) {
                                    if index == 0 { "lime_wool" } else { "red_wool" }
                                } else {
                                    "paper"
                                },
                                option.clone(),
                            );
                            if matches!(field.input, Input::Toggle) {
                                item.name = Some(options[index].clone());
                            }
                            item
                        },
                        action: option,
                        disabled: false,
                        cooldown_ms: 0,
                    })
                    .collect(),
            };
            self.show_menu(owner, &menu).await?;
        }
        Ok(())
    }

    pub(super) async fn finish_form(&mut self, reason: Option<&str>) -> Result<()> {
        self.restore_editor().await?;
        self.close_native_dialog().await?;
        let Some(state) = self.ui.form.take() else {
            return Ok(());
        };
        self.close_menu().await?;
        let interaction = Interaction {
            menu: state.form.id.clone(),
            action: state.form.id.clone(),
            slot: None,
            button: 0,
            click: if reason.is_some() {
                Click::Cancel
            } else {
                Click::Submit
            },
            submission: Some(Submission {
                id: state.form.id,
                values: state.values,
                reason: reason.map(str::to_owned),
            }),
        };
        let output = self
            .network
            .interaction(&self.player, &self.backend.id, &state.owner, interaction)
            .await;
        let restore = output.route.is_none()
            && output.deny.is_none()
            && !output.presentation.iter().any(|p| {
                matches!(
                    p.effect,
                    Effect::Menu { .. } | Effect::Close | Effect::Form { .. }
                )
            });
        Box::pin(self.apply(output)).await?;
        if restore && let Some(menu) = state.previous {
            self.show_menu(state.owner, &menu).await?;
        }
        Ok(())
    }
}
