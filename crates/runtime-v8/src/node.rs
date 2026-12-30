use crate::Project;
use anyhow::{Result, ensure};
use std::{collections::BTreeMap, path::PathBuf};

impl Project {
    // Node can strip types, but cannot lower decorators. Supply only decorated
    // local modules to its loader, leaving dependency resolution to Node.
    pub fn node_sources(&self) -> Result<Vec<u8>> {
        let mut directories = vec![self.root.clone()];
        let mut modules = BTreeMap::new();
        let mut bytes = 0;
        let mut files = 0;
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(directory)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                let path: PathBuf = entry.path();
                files += 1;
                ensure!(files <= 4096, "Too many local project files");
                if kind.is_dir()
                    && !entry.file_name().to_string_lossy().starts_with('.')
                    && entry.file_name() != "node_modules"
                {
                    directories.push(path);
                    continue;
                }
                if !kind.is_file()
                    || !matches!(path.extension().and_then(|s| s.to_str()), Some("ts" | "js"))
                    || path.to_string_lossy().ends_with(".d.ts")
                    || entry.metadata()?.len() > 1024 * 1024
                {
                    continue;
                }
                let source = std::fs::read_to_string(&path)?;
                if !source.contains('@') {
                    continue;
                }
                let Some(code) = super::project::decorated(&path, &source)? else {
                    continue;
                };
                bytes += code.len();
                ensure!(bytes <= 4 * 1024 * 1024, "Decorated modules exceed 4 MiB");
                let key = path
                    .strip_prefix(&self.root)?
                    .to_string_lossy()
                    .replace('\\', "/");
                modules.insert(key, code);
            }
        }
        let sdk = crate::SDK.iter().copied().collect::<BTreeMap<_, _>>();
        Ok(serde_json::to_vec(&(sdk, modules))?)
    }
}
