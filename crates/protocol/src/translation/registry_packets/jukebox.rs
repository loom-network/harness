use std::sync::OnceLock;

use anyhow::Result;

use super::{Target, append, entry, registry, tagged_float, tagged_string, utf};

pub(super) fn fill_missing(payload: &[u8], target: Target) -> Result<Option<Vec<u8>>> {
    static JAVA261: OnceLock<Vec<u8>> = OnceLock::new();
    static JAVA262: OnceLock<Vec<u8>> = OnceLock::new();
    static JAVA264: OnceLock<Vec<u8>> = OnceLock::new();
    let defaults = if target >= Target::Java264 {
        JAVA264.get_or_init(|| placeholders(&["lava_chicken", "tears", "bounce", "flurry"], true))
    } else if target >= Target::Java262 {
        JAVA262.get_or_init(|| placeholders(&["lava_chicken", "tears", "bounce"], false))
    } else {
        JAVA261.get_or_init(|| placeholders(&["lava_chicken", "tears"], false))
    };
    append::required(payload, defaults)
}

fn placeholders(songs: &[&str], inline_sound: bool) -> Vec<u8> {
    let mut packet = registry("minecraft:jukebox_song", songs.len());
    for song in songs {
        // Newer vanilla clients resolve these entries while building item defaults.
        // Older backends cannot play the records, so use a silent sound event.
        entry(&format!("minecraft:{song}"), &mut packet);
        if inline_sound {
            packet.push(10);
            utf("sound_event", &mut packet);
            tagged_string("sound_id", "minecraft:intentionally_empty", &mut packet);
            packet.push(0);
        } else {
            tagged_string("sound_event", "minecraft:intentionally_empty", &mut packet);
        }
        tagged_float("length_in_seconds", 1.0, &mut packet);
        packet.push(10);
        utf("description", &mut packet);
        tagged_string(
            "translate",
            &format!("jukebox_song.minecraft.{song}"),
            &mut packet,
        );
        packet.extend([0, 3]);
        utf("comparator_output", &mut packet);
        packet.extend([0; 5]);
    }
    packet
}
