mod directory;
use crate::routing::{backend::Player, control::Network};
use harness_extension_api::{Event, Input, Output, VERSION};
pub use harness_extension_host::{Descriptor, Extensions};
impl Network {
    pub async fn event(
        &self,
        player: &Player,
        event: Event,
        server: &str,
        argument: &str,
    ) -> Output {
        self.dispatch_event(player, event, server, argument, None)
            .await
    }

    pub async fn dispatch_event(
        &self,
        player: &Player,
        event: Event,
        server: &str,
        argument: &str,
        invocation: Option<harness_commands::Invocation>,
    ) -> Output {
        self.dispatch_input(player, event, server, argument, invocation, None, None)
            .await
    }

    pub async fn interaction(
        &self,
        player: &Player,
        server: &str,
        owner: &str,
        interaction: harness_ui::Interaction,
    ) -> Output {
        let event = match interaction.click {
            harness_ui::Click::Close => Event::MenuClose,
            harness_ui::Click::Submit => Event::FormSubmit,
            harness_ui::Click::Cancel => Event::FormCancel,
            _ => Event::MenuClick,
        };
        self.dispatch_input(
            player,
            event,
            server,
            &interaction.action.clone(),
            None,
            Some(owner),
            Some(interaction),
        )
        .await
    }

    pub async fn owned_event(
        &self,
        player: &Player,
        server: &str,
        owner: &str,
        event: Event,
        argument: &str,
    ) -> Output {
        self.dispatch_input(player, event, server, argument, None, Some(owner), None)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn dispatch_input(
        &self,
        player: &Player,
        event: Event,
        server: &str,
        argument: &str,
        invocation: Option<harness_commands::Invocation>,
        owner: Option<&str>,
        interaction: Option<harness_ui::Interaction>,
    ) -> Output {
        if self.extensions.is_empty() {
            return Output::default();
        }
        let mut input = self.snapshot(player, event, server, argument);
        input.interaction = interaction;
        if let Some(invocation) = invocation {
            input.arguments = serde_json::json!(invocation.arguments);
            input.path = invocation.path;
        }
        if matches!(event, Event::Joined | Event::Switched | Event::Disconnect)
            && let Some(transfer) = self.telemetry.last_transfer(input.player)
        {
            input.arguments = serde_json::json!({"transfer": transfer});
        }
        self.extensions.dispatch_for(input, owner).await
    }

    pub fn snapshot(&self, player: &Player, event: Event, server: &str, argument: &str) -> Input {
        let id = player.profile.player;
        let permissions = self.permissions(id, server).into_iter().collect();
        let targets = if event == Event::Command {
            self.candidates(
                argument.split_whitespace().last().unwrap_or_default(),
                id,
                None,
                true,
            )
            .into_iter()
            .map(|c| harness_extension_api::Target {
                server: c.id,
                slots: c
                    .health
                    .capacity
                    .saturating_sub(c.health.players + c.health.reserved),
            })
            .collect()
        } else {
            Vec::new()
        };
        Input {
            network: self
                .extensions
                .needs_directory()
                .then(|| self.directory(player)),
            interaction: None,
            version: VERSION,
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            event_id: uuid::Uuid::new_v4(),
            state: None,
            config: None,
            store: Default::default(),
            event,
            player: id,
            session: player.session,
            name: player.profile.name.clone(),
            locale: player.locale.clone(),
            lang: self.config.lang.entries(player.locale.as_deref()),
            server: server.into(),
            argument: argument.into(),
            arguments: Default::default(),
            path: Vec::new(),
            permissions,
            targets,
        }
    }
}
