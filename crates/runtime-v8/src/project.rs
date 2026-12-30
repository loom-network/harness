use anyhow::{Context, Result, bail, ensure};
use oxc::{
    allocator::Allocator,
    codegen::Codegen,
    parser::Parser,
    semantic::SemanticBuilder,
    span::SourceType,
    transformer::{HelperLoaderMode, TransformOptions, Transformer},
};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct NodeRequired;

impl std::fmt::Display for NodeRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("This addon requires the Node.js module loader")
    }
}

impl std::error::Error for NodeRequired {}

#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
    pub entry: PathBuf,
    pub name: String,
}

impl Project {
    pub fn uses_node(&self) -> bool {
        self.root.join("node_modules").is_dir() || self.root.join("package.json").is_file()
    }

    pub fn discover(directory: &Path) -> Result<Option<Self>> {
        let name = directory
            .file_name()
            .and_then(|n| n.to_str())
            .context("Invalid addon name")?;
        if name == "data" || name.starts_with('.') {
            return Ok(None);
        }
        let Some(entry) = ["src/index.ts", "src/index.js", "index.ts", "index.js"]
            .into_iter()
            .map(|file| directory.join(file))
            .find(|file| file.is_file())
        else {
            return Ok(None);
        };
        let root = directory.canonicalize()?;
        let entry = entry.canonicalize()?;
        ensure!(
            entry.starts_with(&root),
            "Addon entry is outside its directory"
        );
        Ok(Some(Self {
            root,
            entry,
            name: name.to_owned(),
        }))
    }

    pub fn resolve(&self, parent: &Path, specifier: &str) -> Result<PathBuf> {
        if !specifier.starts_with("./") && !specifier.starts_with("../") {
            ensure!(
                !specifier.starts_with('/') && !specifier.starts_with("file:"),
                "Absolute addon import"
            );
            return Err(NodeRequired.into());
        }
        ensure!(
            !specifier.contains(['\\', ':', '#', '?']),
            "Invalid import {specifier}"
        );
        let base = parent
            .parent()
            .context("Missing module directory")?
            .join(specifier);
        let mut files = vec![base.clone()];
        if base.extension().is_none() {
            files.extend([
                base.with_extension("ts"),
                base.with_extension("js"),
                base.join("index.ts"),
                base.join("index.js"),
            ]);
        } else if base.extension().is_some_and(|ext| ext == "js") {
            files.push(base.with_extension("ts"));
        }
        for file in files {
            if !file.is_file() {
                continue;
            }
            let path = file.canonicalize()?;
            ensure!(
                path.starts_with(&self.root),
                "Import outside addon: {specifier}"
            );
            ensure!(
                matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("ts" | "js")
                ),
                "Unsupported module: {specifier}"
            );
            return Ok(path);
        }
        bail!("Cannot resolve {specifier} from {}", parent.display())
    }

    pub fn read(&self, path: &Path) -> Result<String> {
        let bytes = std::fs::metadata(path)?.len();
        ensure!(
            bytes <= 1024 * 1024,
            "Module exceeds 1 MiB: {}",
            path.display()
        );
        let code = std::fs::read_to_string(path)?;
        if path.extension().is_some_and(|ext| ext == "js") && !code.contains('@') {
            return Ok(code);
        }
        transpile(path, &code, false)
            .map(|output| output.unwrap_or(code))
            .with_context(|| format!("Script error in {}", path.display()))
    }
}

pub(super) fn decorated(path: &Path, code: &str) -> Result<Option<String>> {
    transpile(path, code, true)
}

fn transpile(path: &Path, code: &str, decorators_only: bool) -> Result<Option<String>> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path)?.with_module(true);
    let parsed = Parser::new(&allocator, code, source_type).parse();
    if let Some(error) = parsed.diagnostics.into_iter().next() {
        bail!("{}", error.render_with_source_code(code));
    }
    let mut program = parsed.program;
    let semantic = SemanticBuilder::new().with_enum_eval(true).build(&program);
    if let Some(error) = semantic.diagnostics.into_iter().next() {
        bail!("{}", error.render_with_source_code(code));
    }
    if decorators_only
        && !semantic
            .semantic
            .scoping()
            .has_decorators_or_auto_accessors()
    {
        return Ok(None);
    }
    let mut options = TransformOptions::default();
    options.decorator.legacy = true;
    options.helper_loader.mode = HelperLoaderMode::External;
    let result = Transformer::new(&allocator, path, &options)
        .build_with_scoping(semantic.semantic.into_scoping(), &mut program);
    if let Some(error) = result.diagnostics.into_iter().next() {
        bail!("{}", error.render_with_source_code(code));
    }
    Ok(Some(Codegen::new().build(&program).code))
}
