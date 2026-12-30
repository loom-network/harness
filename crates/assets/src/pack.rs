use anyhow::{Context, Result, ensure};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;
use zip::{ZipWriter, write::SimpleFileOptions};

#[derive(serde::Serialize)]
pub struct Pack {
    pub id: Uuid,
    pub sha1: String,
    pub sha256: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

const METADATA: &[u8] = br#"{"pack":{"pack_format":34,"description":"Harness network assets"}}"#;

fn collect(root: &Path, folder: &Path, files: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        let relative = path
            .strip_prefix(root)?
            .to_str()
            .context("Invalid asset name")?
            .replace('\\', "/");
        ensure!(
            relative.len() <= 240
                && relative.split('/').all(|part| {
                    !part.starts_with('.')
                        && part.bytes().all(|b| {
                            b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)
                        })
                }),
            "Invalid asset path {relative}"
        );
        if kind.is_dir() {
            collect(root, &path, files)?;
        } else {
            ensure!(
                kind.is_file() && relative.split('/').count() >= 2,
                "Invalid asset {relative}"
            );
            ensure!(files.len() < 8192, "Too many resources");
            ensure!(
                files.insert(relative.clone(), path).is_none(),
                "Duplicate asset {relative}"
            );
        }
    }
    Ok(())
}

pub fn build(roots: &[PathBuf]) -> Result<Pack> {
    let mut files = BTreeMap::new();
    for root in roots {
        if root.try_exists()? {
            ensure!(!root.is_symlink(), "Asset directory cannot be a link");
            collect(root, root, &mut files)?;
        }
    }
    ensure!(!files.is_empty(), "No addon assets found");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("pack.mcmeta", options)?;
    zip.write_all(METADATA)?;
    let mut total = 0;
    for (name, file) in files {
        total += file.metadata()?.len();
        ensure!(total <= 128 * 1024 * 1024, "Resource pack too large");
        let data = fs::read(file)?;
        if name.ends_with(".json") {
            serde_json::from_slice::<serde_json::Value>(&data).with_context(|| name.clone())?;
        }
        zip.start_file(format!("assets/{name}"), options)?;
        zip.write_all(&data)?;
    }
    let bytes = zip.finish()?.into_inner();
    let digest = Sha256::digest(&bytes);
    let id = Uuid::from_slice(&digest[..16])?;
    Ok(Pack {
        id,
        sha1: format!("{:x}", Sha1::digest(&bytes)),
        sha256: format!("{digest:x}"),
        bytes,
    })
}

impl Pack {
    pub fn publish(&self, directory: &Path) -> Result<PathBuf> {
        fs::create_dir_all(directory)?;
        let file = directory.join(format!("{}.zip", self.sha256));
        if file.try_exists()? {
            ensure!(fs::read(&file)? == self.bytes, "Pack content mismatch");
            return Ok(file);
        }
        let temp = directory.join(format!("{}.partial", self.sha256));
        let mut writer = fs::File::create_new(&temp)?;
        let result = writer
            .write_all(&self.bytes)
            .and_then(|_| writer.sync_all());
        drop(writer);
        if let Err(error) = result.and_then(|_| fs::rename(&temp, &file)) {
            let _ = fs::remove_file(temp);
            return Err(error.into());
        }
        Ok(file)
    }
}
