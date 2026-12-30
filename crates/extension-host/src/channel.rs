use super::Extensions;
use harness_extension_api::{Event, Input, Output, Publication};

impl Extensions {
    pub async fn publish(
        &self,
        mut input: Input,
        owner: &str,
        request: Publication,
    ) -> Vec<Output> {
        let mut responses = Vec::new();
        input.event = Event::Channel;
        input.argument = request.topic.clone();
        input.arguments = serde_json::json!({"sender":owner,"payload":request.data});
        for plugin in &self.plugins {
            let descriptor = &plugin.descriptor;
            if !descriptor.subscriptions.contains(&request.topic)
                || request
                    .recipient
                    .as_ref()
                    .is_some_and(|name| *name != descriptor.name)
            {
                continue;
            }
            responses.push(
                self.dispatch_for(input.clone(), Some(&descriptor.name))
                    .await,
            );
        }
        responses
    }
}
