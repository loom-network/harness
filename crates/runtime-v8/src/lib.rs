//! JavaScript and TypeScript addon runtime for Harness.
mod modules;
mod node;
mod project;
mod worker;
pub use project::{NodeRequired, Project};
const SDK: &[(&str, &str)] = &[
    ("harness.js", include_str!("../../../sdk/js/harness.js")),
    ("context.js", include_str!("../../../sdk/js/context.js")),
    ("registry.js", include_str!("../../../sdk/js/registry.js")),
    (
        "decorators.js",
        include_str!("../../../sdk/js/decorators.js"),
    ),
    ("adventure.js", include_str!("../../../sdk/js/adventure.js")),
    ("language.js", include_str!("../../../sdk/js/language.js")),
    ("feedback.js", include_str!("../../../sdk/js/feedback.js")),
    ("gui.js", include_str!("../../../sdk/js/gui.js")),
    ("models.js", include_str!("../../../sdk/js/models.js")),
    ("relations.js", include_str!("../../../sdk/js/relations.js")),
];

use anyhow::{Context, Result, bail, ensure};
use harness_extension_api::{Extension, Input, Output, Reader};
use std::sync::{Once, mpsc};
use std::time::Duration;
use v8::{Local, PinScope, Value};

const EVENT_BUDGET: Duration = Duration::from_millis(150);
const MAX_BYTES: usize = 65536;

pub struct JavaScript {
    pub manifest: serde_json::Value,
    requests: mpsc::SyncSender<worker::Request>,
}

impl JavaScript {
    pub fn load(project: Project) -> Result<Self> {
        let path = project.root.clone();
        static INITIALIZE: Once = Once::new();
        INITIALIZE.call_once(|| {
            v8::V8::initialize_platform(v8::new_default_platform(2, false).make_shared());
            v8::V8::initialize();
        });
        let (requests, manifest) =
            worker::start(project).with_context(|| format!("Loading {}", path.display()))?;
        Ok(Self { manifest, requests })
    }
}

impl Extension for JavaScript {
    fn handle(&self, input: &Input) -> Result<Output, String> {
        self.dispatch(input, None)
    }

    fn handle_with_store(&self, input: &Input, reader: Reader) -> Result<Output, String> {
        self.dispatch(input, Some(reader))
    }
}

impl JavaScript {
    fn dispatch(&self, input: &Input, reader: Option<Reader>) -> Result<Output, String> {
        let bytes = serde_json::to_string(input).map_err(|error| error.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err("Addon input exceeds 64 KiB".into());
        }
        let (reply, response) = mpsc::sync_channel(1);
        self.requests
            .try_send(worker::Request {
                bytes,
                reader,
                reply,
                start: std::time::Instant::now(),
            })
            .map_err(|error| format!("V8 worker unavailable: {error}"))?;
        let json = response
            .recv_timeout(EVENT_BUDGET)
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => {
                    harness_extension_api::DEADLINE_EXCEEDED.to_string()
                }
                mpsc::RecvTimeoutError::Disconnected => error.to_string(),
            })??;
        serde_json::from_str(&json).map_err(|error| error.to_string())
    }
}

fn exception(
    caught: &v8::PinnedRef<'_, v8::TryCatch<'_, '_, v8::HandleScope<'_>>>,
    label: &str,
) -> String {
    let message = caught
        .stack_trace()
        .or_else(|| caught.exception())
        .map(|value| value.to_rust_string_lossy(caught))
        .unwrap_or_else(|| "Execution interrupted".into());
    format!("{label}: {message}")
}

fn settle<'s>(scope: &mut PinScope<'s, '_>, value: Local<'s, Value>) -> Result<Local<'s, Value>> {
    let Ok(promise) = Local::<v8::Promise>::try_from(value) else {
        return Ok(value);
    };
    scope.perform_microtask_checkpoint();
    match promise.state() {
        v8::PromiseState::Fulfilled => Ok(promise.result(scope)),
        v8::PromiseState::Rejected => {
            let error = promise.result(scope);
            let stack = error.to_object(scope).and_then(|object| {
                let name = v8::String::new(scope, "stack")?;
                object.get(scope, name.into())
            });
            bail!("{}", stack.unwrap_or(error).to_rust_string_lossy(scope))
        }
        v8::PromiseState::Pending => {
            bail!("Unresolved promise. Only local microtasks are supported.")
        }
    }
}

fn json(scope: &mut PinScope, value: Local<Value>) -> Result<String> {
    let text = v8::json::stringify(scope, value).context("Expected a JSON result")?;
    ensure!(
        text.utf8_length(scope) <= MAX_BYTES,
        "Addon output exceeds 64 KiB"
    );
    Ok(text.to_rust_string_lossy(scope))
}
