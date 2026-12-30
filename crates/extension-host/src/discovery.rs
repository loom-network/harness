use super::{
    Descriptor, Plugin,
    process::{Launcher, Runtime},
};
use anyhow::{Context, Result, ensure};
use harness_runtime_v8::{JavaScript, NodeRequired, Project};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn host() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("HARNESS_JAVA_HOST") {
        return Ok(path.into());
    }
    let executable = std::env::current_exe()?;
    let directory = executable.parent().context("Missing binary folder")?;
    let installed = directory.join("harness-host.jar");
    if installed.is_file() {
        return Ok(installed);
    }
    let development = PathBuf::from("sdk/java/host/build/libs/harness-host-1.0.0.jar");
    ensure!(
        development.is_file(),
        "Missing Java addon host. Install harness-host.jar beside Harness."
    );
    Ok(development)
}

pub fn discover(directory: &Path) -> Result<Vec<Plugin>> {
    if !directory.try_exists()? {
        return Ok(Vec::new());
    }
    let mut files = std::fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|entry| entry.file_name());
    let mut plugins = Vec::new();
    for entry in files {
        let path = entry.path();
        let kind = entry.file_type()?;
        let (manifest, handler): (_, Arc<dyn harness_extension_api::Extension>) =
            if kind.is_file() && path.extension().is_some_and(|ext| ext == "jar") {
                let java = Runtime::load(Launcher::Java {
                    module: path.clone(),
                    host: host()?,
                })?;
                (java.manifest.clone(), Arc::new(java))
            } else if kind.is_dir() {
                let Some(project) = Project::discover(&path)? else {
                    continue;
                };
                script(project)?
            } else {
                continue;
            };
        ensure!(plugins.len() < 32, "Too many addons");
        let mut descriptor: Descriptor = serde_json::from_value(manifest)
            .with_context(|| format!("Invalid addon manifest in {}", path.display()))?;
        ensure!(
            descriptor.name.len() <= 64
                && !descriptor.name.is_empty()
                && descriptor.name.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'_'
                    || b == b'-'),
            "Invalid addon identifier"
        );
        ensure!(
            descriptor.state.is_none()
                && descriptor.module.is_none()
                && descriptor.java_host.is_none(),
            "Addon manifest cannot choose host paths"
        );
        let assets = if kind.is_dir() {
            path.join("assets")
        } else {
            directory.join(&descriptor.name).join("assets")
        };
        if assets.try_exists()? {
            ensure!(
                assets.is_dir() && !assets.is_symlink(),
                "Invalid assets directory"
            );
            descriptor.assets = Some(assets.canonicalize()?);
        }
        let project = if kind.is_dir() {
            path.clone()
        } else {
            directory.join(&descriptor.name)
        };
        if descriptor.web.is_some() {
            ensure!(
                !project.is_symlink(),
                "Web project must be a local directory"
            );
            descriptor.project = Some(project.clone());
        }
        descriptor.catalog = harness_ui::lang::Catalog::addon(
            std::mem::take(&mut descriptor.lang),
            &project.join("lang"),
            &directory.join("lang").join(&descriptor.name),
        )?;
        if let Some(schema) = &descriptor.settings {
            let file = directory
                .join("config")
                .join(format!("{}.json", descriptor.name));
            descriptor.config = Some(
                schema
                    .load(&file)
                    .with_context(|| format!("Invalid settings for {}", descriptor.name))?,
            );
        }
        if descriptor.capabilities.contains("storage") {
            let state = directory.join("data");
            descriptor.state = Some(state.join(format!("{}.json", descriptor.name)));
        }
        plugins.push(Plugin {
            metrics: Default::default(),
            transaction: Default::default(),
            descriptor,
            handler,
        });
    }
    Ok(plugins)
}

fn script(
    project: Project,
) -> Result<(serde_json::Value, Arc<dyn harness_extension_api::Extension>)> {
    if !project.uses_node() {
        match JavaScript::load(project.clone()) {
            Ok(script) => return Ok((script.manifest.clone(), Arc::new(script))),
            Err(error) if error.is::<NodeRequired>() => {}
            Err(error) => return Err(error),
        }
    }
    let node = Runtime::load(Launcher::Node(project))?;
    Ok((node.manifest.clone(), Arc::new(node)))
}
