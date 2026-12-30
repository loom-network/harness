use super::session::Session;
use anyhow::Result;
use harness_extension_api::{Event, Tone};

use crate::routing::control::Network;
use harness_commands::{Argument, Context, Dispatcher, Node};
use uuid::Uuid;

pub fn tree(extensions: &crate::extensions::Extensions) -> Result<Dispatcher> {
    let mut tree = Dispatcher::default();
    tree.register(
        Node::literal("help")
            .runs()
            .then(Node::arg("query", Argument::Greedy).runs()),
    )?;
    tree.register(Node::literal("hub").runs())?;
    tree.register(
        Node::literal("server")
            .runs()
            .then(Node::arg("server", Argument::Server).runs()),
    )?;
    tree.register(
        Node::literal("mode")
            .runs()
            .then(Node::arg("mode", Argument::Mode).runs()),
    )?;
    for node in extensions.command_nodes() {
        tree.register(node)?;
    }
    tree.validate()?;
    Ok(tree)
}

impl Network {
    pub fn context(&self, id: Uuid) -> Context {
        let permissions = self.permissions(id, &self.telemetry.server(id));
        let servers = self
            .config
            .servers
            .keys()
            .chain(self.config.groups.keys())
            .chain(self.config.ordered_routes.keys())
            .filter(|name| {
                self.can_wake(name, id, None)
                    || self.can_queue(name, id, None)
                    || !self.candidates(name, id, None, false).is_empty()
            })
            .cloned()
            .collect();
        let modes = self.config.modes.keys().cloned().collect();
        Context {
            suggestions: Default::default(),
            tooltips: Default::default(),
            self_id: Some(id),
            players: self.telemetry.players(),
            permissions,
            servers,
            modes,
        }
    }
}

impl Session {
    fn trace_rejected_route(&self, root: &str, argument: &str, reason: &str) -> Option<Uuid> {
        let target = match root {
            "server" => argument,
            "hub" => self.network.config.lobby.as_str(),
            "mode" => self
                .network
                .config
                .modes
                .get(argument)
                .map_or(argument, String::as_str),
            _ => return None,
        };
        let mut trace = self.trace("switch");
        let reference = trace.id();
        trace.route(target);
        self.network.route_candidates(
            target,
            self.player.profile.player,
            Some(&self.backend.id),
            false,
            Some(&mut trace),
        );
        trace.finish(false, reason);
        Some(reference)
    }

    pub(super) async fn command_context(&self, line: &str) -> Context {
        let mut context = self.network.context(self.player.profile.player);
        let name = line
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or_default();
        if name == "help" {
            context
                .suggestions
                .insert("query".into(), self.help_suggestions(&context));
        } else if self.network.extensions.handles(name) {
            let result = self
                .network
                .event(&self.player, Event::Resolve, &self.backend.id, line)
                .await;
            context.suggestions = result.suggestions;
            context.tooltips = result.tooltips;
            if let Some(players) = result.players {
                context.players = players;
            }
        }
        context
    }

    pub(super) async fn command(&mut self, command: &str) -> Result<Option<i32>> {
        let mut words = command.split_whitespace();
        words.next();
        self.refresh();
        if !self.network.commands.owns(command) {
            return Ok(None);
        }
        let context = self.command_context(command).await;

        let invocation = match self.network.commands.parse(command, &context) {
            Ok(value) => value,
            Err(error) => {
                let root = command.split_whitespace().next().unwrap_or_default();
                let reference = self.trace_rejected_route(
                    root,
                    words.clone().next().unwrap_or_default(),
                    error.message,
                );
                if error.message == "Permission denied"
                    && let Some(denial) = self.network.telemetry.denied(
                        self.player.profile.player,
                        &self.backend.id,
                        &self.network.commands,
                        command,
                        &context,
                    )
                {
                    let mut input = self.network.snapshot(
                        &self.player,
                        Event::CommandDenied,
                        &self.backend.id,
                        root,
                    );
                    input.arguments = serde_json::json!(denial);
                    self.network.extensions.dispatch(input).await;
                }
                let reason = match error.message {
                    "Permission denied" => self.lang("command.permission", &[("command", root)]),
                    "Missing required argument" => self.lang(
                        "command.missing",
                        &[
                            ("command", root),
                            ("usage", &self.network.commands.usage(command, &context)),
                        ],
                    ),
                    "Server unavailable" => self.lang("travel.unavailable", &[]),
                    "Player unavailable" => self.lang("command.player", &[]),
                    _ => self.lang("command.invalid", &[("command", root)]),
                };
                self.feedback(Tone::Error, reason).await?;
                if let Some(reference) = reference {
                    self.routing_reference(reference).await?;
                }
                return Ok(Some(0));
            }
        };
        let verb = invocation.command.as_str();
        let target = match verb {
            "help" => {
                self.open_help(words.collect::<Vec<_>>().join(" ")).await?;
                return Ok(Some(1));
            }
            "hub" => self.network.config.lobby.clone(),
            "server" | "mode" => {
                let Some(name) = words.next() else {
                    let available = self.network.available(self.player.profile.player);
                    self.notify(Tone::Info, "travel.available", &[("servers", &available)])
                        .await?;
                    return Ok(Some(1));
                };
                if verb == "mode" {
                    self.network
                        .config
                        .modes
                        .get(name)
                        .cloned()
                        .unwrap_or_default()
                } else {
                    name.to_owned()
                }
            }
            _ if self.network.extensions.handles(verb) => {
                if self.player.muted && matches!(verb, "msg" | "reply" | "r" | "tell" | "w") {
                    self.notify(Tone::Warning, "command.muted", &[]).await?;
                    return Ok(Some(0));
                }
                let mut count = 0;
                for branch in invocation.branches() {
                    let result = self
                        .network
                        .dispatch_event(
                            &self.player,
                            Event::Command,
                            &self.backend.id,
                            command,
                            Some(branch),
                        )
                        .await;
                    if let Some(value) = result.result
                        && result.deny.is_none()
                    {
                        count += if invocation.fork { 1 } else { value };
                    }
                    self.apply(result).await?;
                }
                return Ok(Some(count));
            }
            _ => return Ok(None),
        };
        if target == self.backend.id {
            self.notify(Tone::Info, "travel.same", &[("server", &target)])
                .await?;
        } else {
            self.switch(&target, false).await?;
        }
        Ok(Some(1))
    }

    pub(super) async fn plugin_tick(&mut self) -> Result<()> {
        let output = self
            .network
            .event(&self.player, Event::Tick, &self.backend.id, "")
            .await;
        let transfer = output.transfer.clone().zip(output.transfer_owner.clone());
        self.apply(output).await?;
        if let Some((transfer, owner)) = transfer {
            self.group(transfer, &owner).await?;
        }
        Ok(())
    }

    pub(super) async fn messages(
        &mut self,
        messages: Vec<harness_ui::Text>,
        deliveries: Vec<harness_extension_api::Delivery>,
    ) -> Result<()> {
        for message in messages {
            self.feedback(Tone::Info, message).await?;
        }
        for delivery in deliveries {
            self.feedback(Tone::Info, delivery.message).await?;
            self.network
                .event(
                    &self.player,
                    Event::Delivered,
                    &self.backend.id,
                    &delivery.id.to_string(),
                )
                .await;
        }
        Ok(())
    }
}
