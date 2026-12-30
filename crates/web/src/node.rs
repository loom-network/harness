use crate::config::{Framework, Plan};
use anyhow::{Context, Result, ensure};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    time::timeout,
};

pub struct Server {
    pub port: u16,
    _child: Box<Child>,
}

fn command(plan: &Plan, action: &str) -> Command {
    let mut command =
        Command::new(std::env::var_os("HARNESS_NODE").unwrap_or_else(|| "node".into()));
    let framework = match plan.framework {
        Framework::Vite => "vite",
        Framework::Next => "next",
        Framework::Custom => "custom",
        Framework::Static => unreachable!(),
    };
    command
        .current_dir(&plan.root)
        .kill_on_drop(true)
        .env_clear()
        .env(
            "NODE_ENV",
            if plan.development {
                "development"
            } else {
                "production"
            },
        )
        .env("NEXT_TELEMETRY_DISABLED", "1")
        .env("HARNESS_WEB_PORT", plan.port.to_string())
        .env("HARNESS_WEB_ADDON", &plan.name)
        .envs(std::env::vars_os().filter(|(key, _)| {
            matches!(
                key.to_string_lossy().to_ascii_uppercase().as_str(),
                "PATH"
                    | "HOME"
                    | "USERPROFILE"
                    | "APPDATA"
                    | "LOCALAPPDATA"
                    | "SYSTEMROOT"
                    | "WINDIR"
                    | "COMSPEC"
                    | "PATHEXT"
                    | "TEMP"
                    | "TMP"
                    | "TMPDIR"
                    | "LANG"
                    | "TZ"
            )
        }))
        .args([
            "--input-type=module",
            "-e",
            include_str!("runner.mjs"),
            action,
            framework,
        ])
        .arg(
            plan.entry
                .as_deref()
                .unwrap_or_else(|| std::path::Path::new("")),
        )
        .arg(
            plan.output
                .as_deref()
                .unwrap_or_else(|| std::path::Path::new("")),
        )
        .stderr(Stdio::inherit());
    command
}

pub async fn build(plan: &Plan) -> Result<()> {
    let mut child = command(plan, "build")
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .spawn()?;
    let status = timeout(Duration::from_secs(300), child.wait())
        .await
        .context("Web build timed out")??;
    ensure!(status.success(), "Web build failed ({status})");
    Ok(())
}

pub async fn start(plan: &Plan) -> Result<Server> {
    let mut child = command(plan, if plan.development { "dev" } else { "start" })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut lines = BufReader::new(child.stdout.take().context("Missing web output")?).lines();
    let port = timeout(Duration::from_secs(90), async {
        while let Some(line) = lines.next_line().await? {
            if let Some(value) = line.strip_prefix("HARNESS_WEB_READY ") {
                return value.parse::<u16>().context("Invalid web port");
            }
            eprintln!("[{}] {line}", plan.name);
        }
        anyhow::bail!("Web server exited before startup")
    })
    .await
    .context("Web server startup timed out")??;
    ensure!(port != 0, "Missing web server port");
    let name = plan.name.clone();
    tokio::spawn(async move {
        while let Ok(Some(line)) = lines.next_line().await {
            eprintln!("[{name}] {line}");
        }
    });
    Ok(Server {
        port,
        _child: Box::new(child),
    })
}
