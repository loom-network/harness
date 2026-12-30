use anyhow::{Context, Result, ensure};
use harness_extension_api::{Extension, Input, Output, Reader, VERSION};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

pub enum Launcher {
    Java { module: PathBuf, host: PathBuf },
    Node(harness_runtime_v8::Project),
}

impl Launcher {
    fn kind(&self) -> &'static str {
        match self {
            Self::Java { .. } => "Java",
            Self::Node(_) => "Node.js",
        }
    }

    fn command(&self) -> Result<Command> {
        match self {
            Self::Java { module, host } => {
                ensure!(
                    module.is_file() && host.is_file(),
                    "Missing Java addon or host JAR"
                );
                let java = std::env::var_os("HARNESS_JAVA").unwrap_or_else(|| "java".into());
                let mut command = Command::new(java);
                command
                    .args(["-Xmx128m", "-XX:ActiveProcessorCount=2", "-jar"])
                    .arg(host)
                    .arg(module);
                Ok(command)
            }
            Self::Node(project) => {
                let node = std::env::var_os("HARNESS_NODE").unwrap_or_else(|| "node".into());
                let mut command = Command::new(node);
                command
                    .current_dir(&project.root)
                    .args([
                        "--max-old-space-size=96",
                        "--no-warnings",
                        "--input-type=module",
                        "-e",
                    ])
                    .arg(include_str!("../../../sdk/js/node.mjs"))
                    .arg(project.entry.strip_prefix(&project.root)?)
                    .arg(&project.name);
                Ok(command)
            }
        }
    }
}

pub struct Runtime {
    pub manifest: serde_json::Value,
    launcher: Launcher,
    state: Mutex<HostState>,
}

struct HostState {
    process: Option<Process>,
    retry_at: Instant,
}

struct Process {
    child: Child,
    sender: mpsc::SyncSender<Vec<u8>>,
    receiver: mpsc::Receiver<Vec<u8>>,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Runtime {
    pub fn load(launcher: Launcher) -> Result<Self> {
        let (process, manifest) = Process::launch(&launcher)?;
        Ok(Self {
            manifest,
            launcher,
            state: Mutex::new(HostState {
                process: Some(process),
                retry_at: Instant::now(),
            }),
        })
    }

    fn call(&self, input: &Input, reader: Option<Reader>) -> Result<Output> {
        let bytes = serde_json::to_vec(input)?;
        ensure!(bytes.len() <= 65536, "Addon input exceeds budget");
        let mut state = self.state.lock().unwrap();
        if let Some(process) = state.process.as_mut()
            && process.child.try_wait()?.is_some()
        {
            state.process.take();
            state.retry_at = Instant::now();
        }
        if state.process.is_none() {
            ensure!(
                Instant::now() >= state.retry_at,
                "Waiting to restart addon host"
            );
            state.retry_at = Instant::now() + Duration::from_secs(5);
            let (process, manifest) = Process::launch(&self.launcher)?;
            ensure!(
                manifest == self.manifest,
                "Addon changed on disk. Run reload."
            );
            state.process = Some(process);
            eprintln!(
                "Restarted {} host for {}",
                self.launcher.kind(),
                self.manifest["name"]
            );
            // The caller's deadline may have expired during startup. Never replay it.
            anyhow::bail!("Addon host restarted. Retry the command.");
        }
        let process = state.process.as_mut().unwrap();
        if process.sender.try_send(bytes).is_err() {
            state.process.take();
            state.retry_at = Instant::now();
            anyhow::bail!("Addon host closed its input");
        }
        let deadline = Instant::now() + Duration::from_millis(850);
        let value = loop {
            let data = match process
                .receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(data) => data,
                Err(error) => {
                    state.process.take();
                    state.retry_at = Instant::now();
                    if error == mpsc::RecvTimeoutError::Timeout {
                        anyhow::bail!(harness_extension_api::DEADLINE_EXCEEDED);
                    }
                    return Err(error).context("Addon host did not return a response");
                }
            };
            let value: serde_json::Value = serde_json::from_slice(&data)?;
            let Some(query) = value.get("query").and_then(|v| v.as_str()) else {
                break value;
            };
            let response = match reader
                .as_ref()
                .ok_or_else(|| "Storage not granted".to_string())
                .and_then(|read| read(query))
            {
                Ok(data) => serde_json::json!({"data":data}),
                Err(error) => serde_json::json!({"error":error}),
            };
            process.sender.send(serde_json::to_vec(&response)?)?;
        };
        if let Some(error) = value.get("error").and_then(|e| e.as_str()) {
            anyhow::bail!("Addon error: {error}");
        }
        Ok(serde_json::from_value(value)?)
    }
}

impl Process {
    fn launch(launcher: &Launcher) -> Result<(Self, serde_json::Value)> {
        let sources = match launcher {
            Launcher::Node(project) => Some(project.node_sources()?),
            Launcher::Java { .. } => None,
        };
        let mut child = launcher
            .command()?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("Cannot start {} addon host", launcher.kind()))?;
        let mut stdin = child.stdin.take().context("Missing addon host input")?;
        let mut stdout = BufReader::new(child.stdout.take().context("Missing addon host output")?);
        let (sender, input) = mpsc::sync_channel::<Vec<u8>>(1);
        let (output, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while let Ok(mut data) = input.recv() {
                data.push(b'\n');
                if stdin.write_all(&data).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            loop {
                let mut data = Vec::new();
                if stdout
                    .by_ref()
                    .take(65537)
                    .read_until(b'\n', &mut data)
                    .is_err()
                    || data.last() != Some(&b'\n')
                    || output.send(data).is_err()
                {
                    break;
                }
            }
        });
        let process = Process {
            child,
            sender,
            receiver,
        };
        if let Some(sources) = sources {
            process.sender.send(sources)?;
        }
        let hello = process.receiver.recv_timeout(Duration::from_secs(5))?;
        let hello: serde_json::Value = serde_json::from_slice(&hello)?;
        ensure!(hello["version"] == VERSION, "Incompatible addon host");
        Ok((process, hello["manifest"].clone()))
    }
}

impl Extension for Runtime {
    fn deadline(&self) -> Duration {
        Duration::from_secs(1)
    }

    fn handle(&self, event: &Input) -> Result<Output, String> {
        self.call(event, None).map_err(|error| error.to_string())
    }

    fn handle_with_store(&self, event: &Input, reader: Reader) -> Result<Output, String> {
        self.call(event, Some(reader))
            .map_err(|error| error.to_string())
    }
}
