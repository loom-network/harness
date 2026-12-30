use super::Extensions;
use harness_extension_api::{Event, Input, Output};

fn oversized(text: &harness_ui::Text) -> bool {
    serde_json::to_string(text).is_ok_and(|data| data.len() > 8192)
}

impl Extensions {
    pub async fn dispatch(&self, input: Input) -> Output {
        self.dispatch_for(input, None).await
    }

    pub async fn dispatch_for(&self, input: Input, owner: Option<&str>) -> Output {
        let mut result = Output::default();
        let mut input = input;
        if input.network.is_some()
            && let Some(visible) = self.presence(&input).await.visible
            && let Some(network) = input.network.as_mut()
        {
            network.players.retain(|p| visible.contains(&p.id));
        }
        for plugin in &self.plugins {
            let descriptor = &plugin.descriptor;
            if owner.is_some_and(|name| name != descriptor.name) {
                continue;
            }
            let has = |cap: &str| descriptor.capabilities.contains(cap);
            if matches!(input.event, Event::Command | Event::Resolve) {
                let command = input.path.first().map(String::as_str).unwrap_or_else(|| {
                    input
                        .argument
                        .trim_start_matches('/')
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                });
                if !descriptor.commands.iter().any(|name| name == command) {
                    continue;
                }
            } else if owner.is_none()
                && !has("events")
                && !(has("routing") && matches!(input.event, Event::Login | Event::Switch))
            {
                continue;
            }
            let mut event = input.clone();
            event.config = descriptor.config.clone();
            if !has("network") {
                event.network = None;
            }
            let output = plugin.handle(event).await;
            let output = match output {
                Ok(output) => output,
                Err(error) => {
                    eprintln!("Extension {} failed: {error}", descriptor.name);
                    if input.event == Event::Command {
                        result.notice = Some(harness_ui::Text::localized(
                            &input.lang,
                            "command.addon",
                            &[],
                        ));
                        result.tone = Some(harness_extension_api::Tone::Error);
                    }
                    continue;
                }
            };
            if output.publish.len() > 4
                || output.http.len() > 2
                || output.world.len() > 2
                || output.calls.len() > 4
                || output.timers.len() > 16
                || output.broadcasts.len() > 8
                || output.effects.len() > 32
                || output.messages.len() > 64
                || output.deliveries.len() > 64
                || output.deliveries.iter().any(|d| oversized(&d.message))
                || output.messages.iter().any(oversized)
                || output.notice.as_ref().is_some_and(oversized)
                || output.deny.as_ref().is_some_and(|s| s.len() > 1024)
                || output.route.as_ref().is_some_and(|s| s.len() > 32)
                || output
                    .transfer
                    .as_ref()
                    .is_some_and(|transfer| transfer.server.len() > 32)
            {
                continue;
            }
            if input.event == Event::WebRequest {
                if descriptor.web.is_some() && has("web") {
                    result.reply = output.reply;
                }
                return result;
            }
            if input.event == Event::Resolve {
                if output.suggestions.len() <= 32
                    && output.suggestions.values().all(|values| {
                        values.len() <= 256 && values.iter().all(|value| value.len() <= 128)
                    })
                {
                    result.suggestions = output.suggestions;
                    if output.tooltips.len() <= 256 {
                        result.tooltips = output.tooltips;
                    }
                }
                if let Some(players) = output.players
                    && players.len() <= 1024
                    && players.keys().all(|name| name.len() <= 16)
                {
                    result.players = Some(players);
                }
                continue;
            }
            if has("http") && input.event != Event::HttpResult {
                result.http_requests.extend(
                    output
                        .http
                        .into_iter()
                        .filter(|req| !req.id.is_empty() && req.id.len() <= 64)
                        .map(|req| (descriptor.name.clone(), req)),
                );
            }
            if has("loom") && input.event != Event::WorldResult {
                result.world_requests.extend(
                    output
                        .world
                        .into_iter()
                        .filter(|req| !req.id.is_empty() && req.id.len() <= 64)
                        .map(|req| (descriptor.name.clone(), req)),
                );
            }
            if has("timers") {
                result.scheduled.extend(
                    output
                        .timers
                        .into_iter()
                        .filter(|timer| timer.valid())
                        .map(|timer| (descriptor.name.clone(), timer)),
                );
            }
            if has("services") && input.event != Event::Channel {
                result.publications.extend(
                    output
                        .publish
                        .into_iter()
                        .filter(|item| item.valid())
                        .map(|item| (descriptor.name.clone(), item)),
                );
            }
            if has("services") && input.event != Event::ServiceReply {
                result.invocations.extend(
                    output
                        .calls
                        .into_iter()
                        .filter(|call| call.valid())
                        .map(|call| (descriptor.name.clone(), call)),
                );
            }
            if has("messages") {
                result.messages.extend(output.messages);
                result.deliveries.extend(output.deliveries);
            }
            if has("ui") && has("network") && input.event != Event::BroadcastReceipt {
                result.outgoing.extend(
                    output
                        .broadcasts
                        .into_iter()
                        .filter(|b| b.valid())
                        .map(|b| (descriptor.name.clone(), b)),
                );
            }
            if has("ui") {
                let effects = output.effects.into_iter().filter(|effect| {
                    !matches!(effect,harness_extension_api::Effect::Map{image} if image.endpoint.is_some()) || has("http")
                });
                result.presentation.extend(effects.map(|effect| {
                    harness_extension_api::Presentation {
                        assets: descriptor.assets.clone(),
                        owner: descriptor.name.clone(),
                        effect,
                    }
                }));
            }
            if matches!(
                input.event,
                Event::Command
                    | Event::MenuClick
                    | Event::MenuClose
                    | Event::FormSubmit
                    | Event::FormCancel
                    | Event::PackStatus
                    | Event::BroadcastReceipt
                    | Event::Timer
                    | Event::DisplayClick
                    | Event::WorldResult
                    | Event::HttpResult
                    | Event::TransferFailed
                    | Event::TransferCancelled
                    | Event::Chat
                    | Event::CommandInput
                    | Event::Channel
                    | Event::ServiceReply
            ) {
                if output.notice.is_some() {
                    result.notice = output.notice;
                    result.tone = output.tone;
                }
                if output.result.is_some() {
                    result.result = output.result;
                }
            }
            if has("groups")
                && matches!(input.event, Event::Tick | Event::TransferReady)
                && result.transfer.is_none()
                && output.transfer.is_some()
            {
                result.transfer = output.transfer;
                result.transfer_owner = Some(descriptor.name.clone());
            }
            if matches!(input.event, Event::Chat | Event::CommandInput)
                && has("cancel")
                && output.deny.is_some()
            {
                result.deny = output.deny;
                break;
            }
            if matches!(
                input.event,
                Event::Login
                    | Event::Switch
                    | Event::Command
                    | Event::MenuClick
                    | Event::FormSubmit
            ) {
                if has("cancel") && output.deny.is_some() {
                    result.deny = output.deny;
                    break;
                }
                if has("routing") && output.route.is_some() {
                    result.route = output.route;
                }
            }
        }
        result
    }
}
