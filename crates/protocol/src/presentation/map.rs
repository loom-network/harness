use crate::packet::varint;

pub fn map(id: u32, pixels: &[u8], previous: Option<&[u8]>) -> Option<Vec<u8>> {
    if pixels.len() != 16384 {
        return None;
    }
    let (mut x, mut y, mut right, mut bottom) = (0, 0, 127, 127);
    if let Some(old) = previous.filter(|old| old.len() == pixels.len()) {
        (x, y, right, bottom) = (128, 128, 0, 0);
        for (i, (a, b)) in pixels.iter().zip(old).enumerate() {
            if a != b {
                x = x.min(i % 128);
                y = y.min(i / 128);
                right = right.max(i % 128);
                bottom = bottom.max(i / 128);
            }
        }
        if x > right {
            return None;
        }
    }
    let width = right + 1 - x;
    let height = bottom + 1 - y;
    let mut data = vec![0x2c];
    varint(id as usize, &mut data);
    data.extend([0, 1, 0, width as u8, height as u8, x as u8, y as u8]);
    varint(width * height, &mut data);
    for row in y..=bottom {
        data.extend_from_slice(&pixels[row * 128 + x..=row * 128 + right]);
    }
    Some(data)
}

#[test]
fn single_pixel_patch() {
    let before = vec![0; 16384];
    let mut after = before.clone();
    after[2 * 128 + 3] = 34;
    assert_eq!(
        map(5, &after, Some(&before)).unwrap(),
        [44, 5, 0, 1, 0, 1, 1, 3, 2, 1, 34]
    );
    assert!(map(5, &before, Some(&before)).is_none());
}
