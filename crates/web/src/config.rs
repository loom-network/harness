use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub development: bool,
    #[serde(default)]
    pub apps: BTreeMap<String, App>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub port: u16,
    pub development: Option<bool>,
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub preview: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    framework: Framework,
    #[serde(default = "default_root")]
    root: PathBuf,
    entry: Option<PathBuf>,
    output: Option<PathBuf>,
    #[serde(default)]
    spa: bool,
}

fn default_root() -> PathBuf {
    "web".into()
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Framework {
    Vite,
    Next,
    Static,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub name: String,
    pub port: u16,
    pub development: bool,
    pub root: PathBuf,
    pub framework: Framework,
    pub entry: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub spa: bool,
    pub network: bool,
}

fn relative(path: &Path) -> Result<()> {
    ensure!(
        !path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
        "Expected an addon-relative path"
    );
    Ok(())
}

pub(crate) fn inside(base: &Path, path: &Path) -> Result<PathBuf> {
    relative(path)?;
    let resolved = base
        .join(path)
        .canonicalize()
        .with_context(|| format!("Missing {}", path.display()))?;
    ensure!(resolved.starts_with(base), "Web path escapes project");
    Ok(resolved)
}

impl Declaration {
    pub fn validate(&self) -> Result<()> {
        relative(&self.root)?;
        if let Some(entry) = &self.entry {
            relative(entry)?;
        }
        if let Some(output) = &self.output {
            relative(output)?;
            ensure!(
                output
                    .components()
                    .any(|part| matches!(part, Component::Normal(_))),
                "Output must be a subdirectory"
            );
        }
        ensure!(
            self.entry.is_some() == (self.framework == Framework::Custom),
            "Only custom web apps use an entry module"
        );
        ensure!(
            self.framework != Framework::Next || (self.output.is_none() && !self.spa),
            "Next serves its own routes"
        );
        ensure!(
            self.framework != Framework::Custom || !self.spa || self.output.is_some(),
            "SPA fallback requires static output"
        );
        Ok(())
    }

    pub(crate) fn plan(
        &self,
        name: &str,
        base: &Path,
        app: &App,
        development: bool,
    ) -> Result<Plan> {
        self.validate()?;
        let root = inside(&base.canonicalize()?, &self.root)?;
        ensure!(root.is_dir(), "Expected a web directory");
        let entry = self
            .entry
            .as_ref()
            .map(|path| inside(&root, path))
            .transpose()?;
        let output = match self.framework {
            Framework::Vite => Some(self.output.clone().unwrap_or_else(|| "dist".into())),
            Framework::Static => Some(self.output.clone().unwrap_or_else(|| "public".into())),
            _ => self.output.clone(),
        };
        Ok(Plan {
            name: name.to_string(),
            port: app.port,
            development: app.development.unwrap_or(development),
            root,
            framework: self.framework,
            entry,
            output,
            spa: self.spa,
            network: app.network,
        })
    }
}
