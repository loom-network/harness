use anyhow::{Context, Result};
use harness_coordination::{HandoffChange, HandoffRoute};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Clone)]
pub(in crate::routing) struct Journal(Arc<Disk>);

struct Disk {
    directory: PathBuf,
    io: Mutex<()>,
    _lock: File,
}

impl Journal {
    pub(in crate::routing) fn open(directory: PathBuf) -> Result<Self> {
        fs::create_dir_all(&directory)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("proxy.lock"))?;
        lock.try_lock()
            .context("Handoff journal is already in use")?;
        Ok(Self(Arc::new(Disk {
            directory,
            io: Mutex::new(()),
            _lock: lock,
        })))
    }

    async fn get(&self, player: Uuid) -> Result<HandoffRoute> {
        let disk = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let _guard = disk.io.lock().unwrap();
            read(&disk.path(player))
        })
        .await?
    }

    pub(super) async fn update(&self, player: Uuid, change: HandoffChange) -> Result<HandoffRoute> {
        if matches!(change, HandoffChange::Read) {
            return self.get(player).await;
        }
        let disk = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let _guard = disk.io.lock().unwrap();
            let path = disk.path(player);
            let mut route = read(&path)?;
            let previous = route.clone();
            route.apply(change)?;
            if route == previous {
                return Ok(route);
            }
            if route.is_empty() {
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => return Ok(route),
                    Err(error) => return Err(error.into()),
                }
            } else {
                replace(&path, &route)?;
            }
            #[cfg(unix)]
            File::open(&disk.directory)?.sync_all()?;
            Ok(route)
        })
        .await?
    }
}

impl Disk {
    fn path(&self, player: Uuid) -> PathBuf {
        self.directory.join(format!("{player}.json"))
    }
}

fn read(path: &Path) -> Result<HandoffRoute> {
    match fs::read(path) {
        Ok(contents) => serde_json::from_slice(&contents).context("Invalid handoff journal entry"),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(HandoffRoute::default()),
        Err(error) => Err(error.into()),
    }
}

fn replace(path: &Path, route: &HandoffRoute) -> Result<()> {
    let staged = path.with_extension("next");
    let result = (|| {
        let mut file = File::create(&staged)?;
        file.write_all(&serde_json::to_vec(route)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&staged, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(staged);
    }
    result
}
