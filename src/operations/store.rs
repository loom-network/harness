use crate::config::Config;
use anyhow::{Result, bail};
use harness_store::{Selection, Store};

pub async fn cli(path: &str, args: Vec<String>) -> Result<()> {
    let config = Config::load(path)?;
    let store = Store::new(config.store)?;
    match args.as_slice() {
        [action] if action == "status" => {
            let database = store.database().await?;
            let mut names = database.namespaces(&store.namespace_prefix()).await?;
            names.sort();
            for namespace in names {
                let snapshot = database.read(&namespace, Selection::All).await?;
                println!(
                    "{namespace} revision {} records {}",
                    snapshot.revision,
                    snapshot.records.len()
                );
            }
        }
        [action, target] if action == "migrate" => {
            let dest = Config::load(target)?;
            let output = Store::new(dest.store)?;
            let count = store.migrate(&output).await?;
            println!("Copied and verified {count} records.");
        }
        [action] if action == "import" => {
            let dir = config.addon_dir.unwrap().join("data");
            let mut imported = 0;
            if dir.is_dir() {
                for file in std::fs::read_dir(dir)? {
                    let file = file?;
                    let path = file.path();
                    if path.extension().and_then(|s| s.to_str()) != Some("json")
                        || !file.file_type()?.is_file()
                    {
                        continue;
                    }
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default();
                    if harness_extension_host::import_legacy(&store, name, Some(&path)).await? {
                        imported += 1;
                    }
                }
            }
            println!("Imported {imported} legacy addon stores.");
        }
        _ => bail!("Expected store status, store import or store migrate <destination.toml>"),
    }
    Ok(())
}
