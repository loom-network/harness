use anyhow::{Context, Result, ensure};
use image::{ImageFormat, ImageReader, Rgba, RgbaImage, imageops};
use std::io::Cursor;
use std::path::Path;

pub fn read(root: &Path, path: &str) -> Result<Vec<u8>> {
    let root = root.canonicalize()?;
    let path = root.join(path).canonicalize()?;
    ensure!(
        path.starts_with(&root) && path.is_file(),
        "Asset outside the addon"
    );
    ensure!(
        path.metadata()?.len() <= 8 * 1024 * 1024,
        "Asset exceeds 8 MiB"
    );
    Ok(std::fs::read(path)?)
}

pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    ensure!(bytes.len() <= 8 * 1024 * 1024, "Image exceeds 8 MiB");
    let format = image::guess_format(bytes)?;
    ensure!(
        matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        ),
        "Expected PNG, JPEG or WebP"
    );
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

pub fn crop(image: &RgbaImage, x: u32, y: u32, width: u32, height: u32) -> Result<RgbaImage> {
    ensure!(
        width > 0
            && height > 0
            && x.saturating_add(width) <= image.width()
            && y.saturating_add(height) <= image.height(),
        "Invalid crop"
    );
    Ok(imageops::crop_imm(image, x, y, width, height).to_image())
}

pub fn resize(image: &RgbaImage, width: u32, height: u32) -> Result<RgbaImage> {
    ensure!(
        (1..=2048).contains(&width) && (1..=2048).contains(&height),
        "Invalid image size"
    );
    Ok(imageops::resize(
        image,
        width,
        height,
        imageops::FilterType::Lanczos3,
    ))
}

pub fn composite(base: &mut RgbaImage, overlay: &RgbaImage, x: i32, y: i32) {
    imageops::overlay(base, overlay, i64::from(x), i64::from(y));
}

pub fn qr(value: &str) -> Result<RgbaImage> {
    ensure!(!value.is_empty() && value.len() <= 512, "Invalid QR text");
    let qr = qrcode::QrCode::new(value)?;
    let width = qr.width();
    let scale = 128 / (width + 8);
    ensure!(scale > 0, "QR image exceeds one map");
    let mut result = RgbaImage::from_pixel(128, 128, Rgba([255; 4]));
    let offset = (128 - width * scale) / 2;
    for (i, pixel) in qr.to_colors().iter().enumerate() {
        if *pixel != qrcode::Color::Dark {
            continue;
        }
        let x = offset + (i % width) * scale;
        let y = offset + (i / width) * scale;
        for px in x..x + scale {
            for py in y..y + scale {
                result.put_pixel(px as u32, py as u32, Rgba([0, 0, 0, 255]));
            }
        }
    }
    Ok(result)
}

pub fn draw_text(
    canvas: &mut RgbaImage,
    bytes: &[u8],
    value: &str,
    origin: [i32; 2],
    size: f32,
    color: [u8; 4],
) -> Result<()> {
    ensure!(
        (1.0..=128.0).contains(&size) && value.len() <= 512,
        "Invalid text overlay"
    );
    let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .map_err(|error| anyhow::anyhow!(error))
        .context("Invalid font")?;
    let mut x = origin[0];
    for c in value.chars() {
        let (metrics, bitmap) = font.rasterize(c, size);
        let mut glyph = RgbaImage::new(metrics.width as u32, metrics.height as u32);
        for (pixel, alpha) in glyph.pixels_mut().zip(bitmap) {
            let mut rgba = color;
            rgba[3] = ((u16::from(alpha) * u16::from(color[3])) / 255) as u8;
            *pixel = Rgba(rgba);
        }
        let y = origin[1]
            .saturating_sub(metrics.ymin)
            .saturating_sub(metrics.height as i32);
        composite(canvas, &glyph, x.saturating_add(metrics.xmin), y);
        x = x.saturating_add(metrics.advance_width.round() as i32);
    }
    Ok(())
}
