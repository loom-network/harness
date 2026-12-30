use crate::{EVENT_BUDGET, exception, json, modules, project::Project, settle};
use anyhow::{Context, Result, ensure};
use std::{
    cell::RefCell,
    sync::mpsc,
    time::{Duration, Instant},
};
use v8::{Global, Local, OwnedIsolate, PinScope};

pub struct Request {
    pub bytes: String,
    pub reader: Option<harness_extension_api::Reader>,
    pub reply: mpsc::SyncSender<Result<String, String>>,
    pub start: Instant,
}

type Ready = (mpsc::SyncSender<Request>, serde_json::Value);

pub fn start(project: Project) -> Result<Ready> {
    let (requests, receiver) = mpsc::sync_channel::<Request>(16);
    let (ready, result) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name(format!("v8-{}", project.name))
        .spawn(move || {
            let mut worker = match Worker::new(&project) {
                Ok(worker) => worker,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            if ready.send(Ok(worker.manifest.clone())).is_err() {
                return;
            }
            while let Ok(request) = receiver.recv() {
                if request.start.elapsed() >= EVENT_BUDGET {
                    let _ = request
                        .reply
                        .send(Err(harness_extension_api::DEADLINE_EXCEEDED.into()));
                    continue;
                }
                let result = worker.dispatch(&request);
                let timed_out = worker.failed();
                let result = if timed_out {
                    Err(anyhow::anyhow!(harness_extension_api::DEADLINE_EXCEEDED))
                } else {
                    result
                };
                let _ = request
                    .reply
                    .send(result.map_err(|error| format!("{error:#}")));
                if timed_out {
                    let manifest = worker.manifest.clone();
                    drop(worker);
                    let Ok(restarted) = Worker::new(&project) else {
                        break;
                    };
                    if restarted.manifest != manifest {
                        break;
                    }
                    worker = restarted;
                }
            }
        })?;
    let manifest = result
        .recv_timeout(Duration::from_secs(8))
        .context("V8 startup timed out")??;
    Ok((requests, manifest))
}

thread_local! {
    static HEAP_GUARD: RefCell<Option<v8::IsolateHandle>> = const { RefCell::new(None) };
}

extern "C" fn limit_memory(_: *mut std::ffi::c_void, limit: usize, _: usize) -> usize {
    HEAP_GUARD.with(|guard| {
        if let Some(handle) = guard.borrow().as_ref() {
            handle.terminate_execution();
        }
    });
    // Leave space to unwind the interrupted script.
    limit.saturating_add(16 * 1024 * 1024)
}

struct Worker {
    context: Global<v8::Context>,
    handler: Global<v8::Function>,
    manifest: serde_json::Value,
    timer: mpsc::Sender<(Duration, mpsc::Receiver<()>)>,
    isolate: OwnedIsolate,
}

fn timer(isolate: &OwnedIsolate) -> mpsc::Sender<(Duration, mpsc::Receiver<()>)> {
    let (sender, receiver) = mpsc::channel::<(Duration, mpsc::Receiver<()>)>();
    let handle = isolate.thread_safe_handle();
    std::thread::spawn(move || {
        while let Ok((duration, done)) = receiver.recv() {
            if let Err(mpsc::RecvTimeoutError::Timeout) = done.recv_timeout(duration) {
                handle.terminate_execution();
            }
        }
    });
    sender
}

fn log(scope: &mut PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    let text = (0..args.length().min(16))
        .map(|index| args.get(index).to_rust_string_lossy(scope))
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("[V8] {}", text.chars().take(1024).collect::<String>());
}

fn read_document(
    scope: &mut PinScope,
    args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let context = scope.get_current_context();
    let reader = context
        .get_slot::<Option<harness_extension_api::Reader>>()
        .and_then(|reader| reader.as_ref().clone());
    let query = args.get(0).to_rust_string_lossy(scope);
    let response = reader
        .ok_or_else(|| "Storage not granted".to_string())
        .and_then(|read| read(&query));
    match response {
        Ok(value) => {
            if let Some(text) = v8::String::new(scope, &value) {
                result.set(text.into());
            }
        }
        Err(error) => {
            if let Some(text) = v8::String::new(scope, &error) {
                let exception = v8::Exception::error(scope, text);
                scope.throw_exception(exception);
            }
        }
    }
}

fn setup(
    scope: &mut PinScope,
    project: &Project,
) -> Result<(Global<v8::Function>, serde_json::Value)> {
    let console = v8::Object::new(scope);
    let logger = v8::Function::new(scope, log).context("Cannot create addon logger")?;
    for name in ["log", "info", "warn", "error"] {
        let key = v8::String::new(scope, name).unwrap();
        console.set(scope, key.into(), logger.into());
    }
    let global = scope.get_current_context().global(scope);
    let key = v8::String::new(scope, "console").unwrap();
    global.set(scope, key.into(), console.into());
    let value = modules::evaluate(scope, project)?;
    let addon = value.to_object(scope).context("Missing addon exports")?;
    let key = v8::String::new(scope, "manifest").unwrap();
    let manifest = addon
        .get(scope, key.into())
        .context("Missing addon manifest")?;
    let manifest = serde_json::from_str(&json(scope, manifest)?)?;
    let key = v8::String::new(scope, "dispatch").unwrap();
    let handler = addon
        .get(scope, key.into())
        .context("Missing addon handler")?;
    let handler =
        Local::<v8::Function>::try_from(handler).map_err(|_| anyhow::anyhow!("Invalid handler"))?;
    Ok((Global::new(scope, handler), manifest))
}

impl Worker {
    fn new(project: &Project) -> Result<Self> {
        let params = v8::CreateParams::default().heap_limits(0, 64 * 1024 * 1024);
        let mut isolate = v8::Isolate::new(params);
        HEAP_GUARD.with(|guard| *guard.borrow_mut() = Some(isolate.thread_safe_handle()));
        isolate.add_near_heap_limit_callback(limit_memory, std::ptr::null_mut());
        let timer = timer(&isolate);
        let (done, deadline) = mpsc::channel();
        timer
            .send((Duration::from_secs(5), deadline))
            .map_err(|_| anyhow::anyhow!("V8 timer stopped"))?;
        let (context, handler, manifest) = {
            v8::scope!(let scope, &mut isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            let (handler, manifest) = setup(scope, project)?;
            (Global::new(scope, context), handler, manifest)
        };
        drop(done);
        Ok(Self {
            context,
            handler,
            manifest,
            timer,
            isolate,
        })
    }

    fn failed(&self) -> bool {
        self.isolate.is_execution_terminating()
    }

    fn dispatch(&mut self, request: &Request) -> Result<String> {
        let remaining = EVENT_BUDGET.saturating_sub(request.start.elapsed());
        ensure!(
            !remaining.is_zero(),
            harness_extension_api::DEADLINE_EXCEEDED
        );
        let (done, deadline) = mpsc::channel();
        self.timer
            .send((remaining, deadline))
            .map_err(|_| anyhow::anyhow!("V8 timer stopped"))?;
        let result = self.call(request);
        drop(done);
        result
    }

    fn call(&mut self, request: &Request) -> Result<String> {
        v8::scope!(let scope, &mut self.isolate);
        let context = Local::new(scope, &self.context);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::tc_scope!(let caught, scope);
        let argument =
            v8::String::new(caught, &request.bytes).context("Cannot allocate addon input")?;
        let query = v8::Function::new(caught, read_document).context("Missing model reader")?;
        let event = v8::json::parse(caught, argument).context("Invalid addon input")?;
        let handler = Local::new(caught, &self.handler);
        let receiver = v8::undefined(caught);
        context.set_slot(std::rc::Rc::new(request.reader.clone()));
        let value = handler
            .call(caught, receiver.into(), &[event, query.into()])
            .with_context(|| exception(caught, "V8 addon failed"))
            .and_then(|value| settle(caught, value));
        context.remove_slot::<Option<harness_extension_api::Reader>>();
        json(caught, value?)
    }
}
