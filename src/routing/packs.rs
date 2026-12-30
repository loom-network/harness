use super::control::Network;
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use harness_ui::image::Pack;
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};
use tokio::{net::TcpListener, sync::OnceCell};

type Files = Arc<RwLock<HashMap<String, axum::body::Bytes>>>;

#[derive(Default)]
pub struct LocalPacks {
    port: OnceCell<u16>,
    files: Files,
}

async fn download(State(files): State<Files>, Path(name): Path<String>) -> impl IntoResponse {
    let bytes = files.read().unwrap().get(&name).cloned();
    match bytes {
        Some(bytes) => ([(header::CONTENT_TYPE, "application/zip")], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

impl Network {
    pub async fn publish_pack(&self, root: &std::path::Path, pack: &mut Pack) -> Result<()> {
        let Some(path) = pack.url.strip_prefix("asset:") else {
            return Ok(());
        };
        ensure!(
            self.config.listen.ip().is_loopback(),
            "Local packs require a loopback proxy"
        );
        ensure!(
            !pack.required && path.ends_with(".zip"),
            "Expected an optional ZIP asset"
        );
        let bytes = harness_assets::image::read(root, path)?;
        ensure!(bytes.starts_with(b"PK\x03\x04"), "Invalid pack archive");
        let sha1 = format!("{:x}", Sha1::digest(&bytes));
        ensure!(
            pack.sha1.is_empty() || pack.sha1.eq_ignore_ascii_case(&sha1),
            "Mismatched pack hash"
        );
        let name = format!("{sha1}.zip");
        let service = &self.local_packs;
        {
            let mut files = service.files.write().unwrap();
            ensure!(
                files.contains_key(&name) || files.len() < 8,
                "Too many local packs"
            );
            files.entry(name.clone()).or_insert_with(|| bytes.into());
        }
        let port = service
            .port
            .get_or_try_init(|| async {
                let listener = TcpListener::bind("127.0.0.1:0").await?;
                let port = listener.local_addr()?.port();
                let router = Router::new()
                    .route("/{name}", get(download))
                    .with_state(service.files.clone());
                tokio::spawn(async move {
                    if let Err(error) = axum::serve(listener, router).await {
                        eprintln!("Pack service failed: {error}");
                    }
                });
                Ok::<_, std::io::Error>(port)
            })
            .await
            .context("Cannot serve local pack")?;
        pack.sha1 = sha1;
        pack.url = format!("http://127.0.0.1:{port}/{name}");
        Ok(())
    }
}
