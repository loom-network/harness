use super::components::{component, named};
use crate::{
    packet::{string, varint},
    registry,
};
use anyhow::{Result, ensure};
use harness_ui::{Item, Profile};

fn profile(head: &Profile, out: &mut Vec<u8>) -> Result<()> {
    out.push(u8::from(head.name.is_some()));
    if let Some(name) = &head.name {
        ensure!(!name.is_empty() && name.len() <= 16, "Invalid profile name");
        string(name, out);
    }
    out.push(u8::from(head.uuid.is_some()));
    if let Some(uuid) = head.uuid {
        out.extend_from_slice(uuid.as_bytes());
    }
    out.push(u8::from(head.texture.is_some()));
    if let Some(texture) = &head.texture {
        ensure!(texture.len() <= 8192, "Texture property too large");
        string("textures", out);
        string(texture, out);
        out.push(u8::from(head.signature.is_some()));
        if let Some(signature) = &head.signature {
            string(signature, out);
        }
    }
    Ok(())
}

pub fn slot(item: &Item) -> Result<Vec<u8>> {
    let id = registry::item(&item.material)?;
    ensure!(
        id != 0 && (1..=64).contains(&item.count),
        "Invalid display item"
    );
    ensure!(
        item.lore.len() <= 64 && item.data.len() <= 32 && item.enchantments.len() <= 32,
        "Too many item components"
    );
    let mut data = Vec::new();
    let mut count = 0;
    macro_rules! add {
        ($kind:expr) => {{
            count += 1;
            varint($kind, &mut data);
            &mut data
        }};
    }
    if let Some(text) = &item.name {
        component(text, add!(5))?;
    }
    if !item.lore.is_empty() {
        let bytes = add!(7);
        varint(item.lore.len(), bytes);
        for line in &item.lore {
            component(line, bytes)?;
        }
    }
    if !item.enchantments.is_empty() {
        let bytes = add!(9);
        varint(item.enchantments.len(), bytes);
        for (name, level) in &item.enchantments {
            ensure!(*level > 0, "Invalid enchantment level");
            varint(registry::enchantment(name)?, bytes);
            varint(*level as usize, bytes);
        }
        bytes.push(1);
    }
    for (kind, number) in [(3, item.damage), (13, item.model), (26, item.map_id)] {
        if let Some(number) = number {
            ensure!(number <= i32::MAX as u32, "Component number too large");
            varint(number as usize, add!(kind));
        }
    }
    if item.unbreakable {
        add!(4).push(1);
    }
    if item.hide_additional_tooltip {
        let _ = add!(14);
    }
    if item.hide_tooltip {
        let _ = add!(15);
    }
    if let Some(glint) = item.glint {
        add!(18).push(u8::from(glint));
    }
    if let Some(head) = &item.head {
        profile(head, add!(47))?;
    }
    if !item.data.is_empty() {
        let bytes = add!(0);
        bytes.push(10);
        for (key, value) in &item.data {
            ensure!(
                key.len() <= 64 && value.len() <= 1024,
                "Item metadata too large"
            );
            named(key, value, bytes)?;
        }
        bytes.push(0);
    }
    ensure!(data.len() <= 65536, "Item is too large");
    let mut out = Vec::new();
    varint(item.count as usize, &mut out);
    varint(id, &mut out);
    varint(count, &mut out);
    out.push(0);
    out.extend(data);
    Ok(out)
}
