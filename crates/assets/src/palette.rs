use image::RgbaImage;

// MapColor indexed by material color ID in protocol 767.
const COLORS: [u32; 62] = [
    0, 8368696, 16247203, 13092807, 16711680, 10526975, 10987431, 31744, 16777215, 10791096,
    9923917, 7368816, 4210943, 9402184, 16776437, 14188339, 11685080, 6724056, 15066419, 8375321,
    15892389, 5000268, 10066329, 5013401, 8339378, 3361970, 6704179, 6717235, 10040115, 1644825,
    16445005, 6085589, 4882687, 55610, 8476209, 7340544, 13742497, 10441252, 9787244, 7367818,
    12223780, 6780213, 10505550, 3746083, 8874850, 5725276, 8014168, 4996700, 4993571, 5001770,
    9321518, 2430480, 12398641, 9715553, 6035741, 1474182, 3837580, 5647422, 1356933, 6579300,
    14200723, 8365974,
];

fn palette() -> Vec<(u8, [i32; 3])> {
    let mut palette = Vec::new();
    for (index, color) in COLORS.iter().enumerate().skip(1) {
        let [_, red, green, blue] = color.to_be_bytes();
        for (shade, brightness) in [180, 220, 255, 135].into_iter().enumerate() {
            let rgb = [red, green, blue].map(|c| i32::from(c) * brightness / 255);
            palette.push(((index * 4 + shade) as u8, rgb));
        }
    }
    palette
}

pub fn quantize(image: &RgbaImage) -> Vec<u8> {
    let palette = palette();
    let mut cache = std::collections::HashMap::new();
    image
        .pixels()
        .map(|pixel| {
            let [red, green, blue, alpha] = pixel.0;
            if alpha < 128 {
                return 0;
            }
            let key = [red, green, blue];
            if let Some(color) = cache.get(&key) {
                return *color;
            }
            let [r, g, b] = key.map(i32::from);
            let color = palette
                .iter()
                .min_by_key(|(_, [pr, pg, pb])| {
                    3 * (r - pr).pow(2) + 4 * (g - pg).pow(2) + 2 * (b - pb).pow(2)
                })
                .unwrap()
                .0;
            if cache.len() < 32768 {
                cache.insert(key, color);
            }
            color
        })
        .collect()
}

pub fn tiles(image: &RgbaImage) -> Vec<Vec<u8>> {
    let mut tiles = Vec::new();
    for y in (0..image.height()).step_by(128) {
        for x in (0..image.width()).step_by(128) {
            let mut tile = RgbaImage::new(128, 128);
            let w = (image.width() - x).min(128);
            let h = (image.height() - y).min(128);
            let source = image::imageops::crop_imm(image, x, y, w, h);
            image::imageops::overlay(&mut tile, &source.to_image(), 0, 0);
            tiles.push(quantize(&tile));
        }
    }
    tiles
}
