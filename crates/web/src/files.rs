use anyhow::{Context, Result, ensure};
use axum::{
    body::Bytes,
    extract::Request,
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use std::{collections::HashMap, path::Path};

pub struct Files {
    files: HashMap<String, (String, Bytes)>,
    spa: bool,
}

impl Files {
    pub fn load(root: &Path, spa: bool) -> Result<Self> {
        let mut files = HashMap::new();
        let mut dirs = vec![root.to_path_buf()];
        let mut remaining = 256 * 1024 * 1024;
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                let kind = entry.file_type()?;
                ensure!(!kind.is_symlink(), "Symlinks in web output are unsupported");
                if kind.is_dir() {
                    dirs.push(path);
                } else if kind.is_file() {
                    let name = path
                        .strip_prefix(root)?
                        .to_str()
                        .context("Invalid web filename")?
                        .replace('\\', "/");
                    ensure!(
                        files.len() < 16384 && entry.metadata()?.len() <= remaining,
                        "Web output too large"
                    );
                    let data = std::fs::read(&path)?;
                    remaining = remaining
                        .checked_sub(data.len() as u64)
                        .context("Web output too large")?;
                    let mime = mime_guess::from_path(&path)
                        .first_or_octet_stream()
                        .to_string();
                    files.insert(name, (mime, data.into()));
                }
            }
        }
        ensure!(
            files.contains_key("index.html"),
            "Missing index.html in web output"
        );
        Ok(Self { files, spa })
    }

    pub fn serve(&self, request: Request) -> Response {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return (
                StatusCode::METHOD_NOT_ALLOWED,
                [(header::ALLOW, "GET, HEAD")],
            )
                .into_response();
        }
        let Some(path) = decode(request.uri().path().trim_start_matches('/')) else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let file = self
            .files
            .get(&path)
            .or_else(|| {
                let index = if path.is_empty() {
                    "index.html".into()
                } else {
                    format!("{}/index.html", path.trim_end_matches('/'))
                };
                self.files.get(&index)
            })
            .or_else(|| {
                let html = request
                    .headers()
                    .get(header::ACCEPT)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.contains("text/html"));
                if self.spa && html && !path.rsplit('/').next().unwrap_or_default().contains('.') {
                    self.files.get("index.html")
                } else {
                    None
                }
            });
        let Some((mime, data)) = file else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let body = if request.method() == Method::HEAD {
            Bytes::new()
        } else {
            data.clone()
        };
        (
            [
                (header::CONTENT_TYPE, mime.to_string()),
                (header::CONTENT_LENGTH, data.len().to_string()),
                (header::CACHE_CONTROL, "no-cache".to_string()),
            ],
            body,
        )
            .into_response()
    }
}

fn decode(path: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut input = path.bytes();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let hi = (input.next()? as char).to_digit(16)?;
            let lo = (input.next()? as char).to_digit(16)?;
            bytes.push((hi * 16 + lo) as u8);
        } else {
            bytes.push(byte);
        }
    }
    let value = String::from_utf8(bytes).ok()?;
    if value.contains(['\\', '\0']) || value.split('/').any(|part| matches!(part, "." | "..")) {
        return None;
    }
    Some(value)
}
