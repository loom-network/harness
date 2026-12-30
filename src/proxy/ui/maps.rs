use super::Session;
use anyhow::{Result, ensure};
use harness_assets::{image, palette};
use harness_ui::image::MapImage;
use std::path::PathBuf;

pub(super) struct Tile {
    owner: String,
    pub(super) pixels: Vec<u8>,
}

fn render(
    root: Option<PathBuf>,
    request: MapImage,
    remote: Option<Vec<u8>>,
) -> Result<Vec<Vec<u8>>> {
    let read = |path: &str| {
        image::read(
            root.as_deref()
                .ok_or_else(|| anyhow::anyhow!("No assets"))?,
            path,
        )
    };
    let [columns, rows] = request.grid.unwrap_or([1, 1]);
    ensure!(
        (1..=4).contains(&columns) && (1..=4).contains(&rows),
        "Invalid map grid"
    );
    let mut canvas = match (request.asset, request.qr, remote) {
        (Some(path), None, None) => image::decode(&read(&path)?)?,
        (None, Some(value), None) => image::qr(&value)?,
        (None, None, Some(data)) => image::decode(&data)?,
        _ => anyhow::bail!("Choose one image source"),
    };
    if request.avatar {
        ensure!(
            canvas.width() == 64 && matches!(canvas.height(), 32 | 64),
            "Expected a player skin"
        );
        let mut face = image::crop(&canvas, 8, 8, 8, 8)?;
        image::composite(&mut face, &image::crop(&canvas, 40, 8, 8, 8)?, 0, 0);
        canvas = face;
    }
    if let Some([x, y, w, h]) = request.crop {
        canvas = image::crop(&canvas, x, y, w, h)?;
    }
    let mut result = image::resize(&canvas, columns * 128, rows * 128)?;
    if let Some(overlay) = request.overlay {
        let layer = image::decode(&read(&overlay.asset)?)?;
        image::composite(
            &mut result,
            &layer,
            overlay.position[0],
            overlay.position[1],
        );
    }
    if let Some(label) = request.label {
        image::draw_text(
            &mut result,
            &read(&label.font)?,
            &label.value,
            label.position,
            label.size,
            label.color,
        )?;
    }
    Ok(palette::tiles(&result))
}

impl Session {
    pub(super) async fn map_image(
        &mut self,
        owner: String,
        root: Option<PathBuf>,
        request: MapImage,
    ) -> Result<()> {
        let first = request.id;
        if !(1_000_000_000..=2_000_000_000).contains(&first) {
            return Ok(());
        }
        let [w, h] = request.grid.unwrap_or([1, 1]);
        let ids = first..first + w.saturating_mul(h).min(16);
        if ids.clone().any(|id| {
            self.ui
                .maps
                .get(&id)
                .is_some_and(|tile| tile.owner != owner)
        }) || self.ui.maps.len() + ids.filter(|id| !self.ui.maps.contains_key(id)).count() > 64
        {
            return Ok(());
        }
        let remote = if let Some(endpoint) = &request.endpoint {
            match self.image_bytes(&owner, endpoint).await {
                Ok(bytes) => Some(bytes),
                Err(error) => {
                    eprintln!("Invalid image by {owner}: {error}");
                    return Ok(());
                }
            }
        } else {
            None
        };
        let tiles = match tokio::task::spawn_blocking(move || render(root, request, remote)).await?
        {
            Ok(tiles) => tiles,
            Err(error) => {
                eprintln!("Invalid map by {owner}: {error}");
                return Ok(());
            }
        };
        for (offset, pixels) in tiles.into_iter().enumerate() {
            let id = first + offset as u32;
            let previous = self.ui.maps.get(&id).map(|tile| tile.pixels.as_slice());
            if let Some(packet) = harness_protocol::presentation::map(id, &pixels, previous) {
                self.client.send(&packet).await?;
                self.ui.maps.insert(
                    id,
                    Tile {
                        owner: owner.clone(),
                        pixels,
                    },
                );
            }
        }
        Ok(())
    }
}
