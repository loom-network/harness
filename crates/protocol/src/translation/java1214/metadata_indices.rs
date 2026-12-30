// Generated from minecraft-data 3.120.0. Do not edit by hand.
// Regenerate with node tools/protocol/generate-entity-tables.cjs.

#[rustfmt::skip]
pub(in crate::translation) fn indices(entity_type: usize) -> &'static [i8] {
    match entity_type {
        4 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11], // arrow
        10 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, -1, 11, 12, 13], // boat
        17 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, -1, 11, 12, 13], // chest_boat
        24 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19], // dolphin
        48 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17], // glow_squid
        109 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12], // trident
        _ => &[],
    }
}
