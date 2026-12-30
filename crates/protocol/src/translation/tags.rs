use super::{Flow, Registry, Target, java264};
use crate::packet::{Fields, string, varint};
use anyhow::{Result, ensure};

pub(super) fn rewrite(payload: &[u8], target: Target) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(payload);
    let registries = fields.int()?;
    ensure!(
        registries <= fields.rest().len(),
        "Invalid tag registry count"
    );
    let mut output = Vec::with_capacity(payload.len());
    let mut changed = false;
    varint(registries, &mut output);
    for _ in 0..registries {
        let key = fields.string(32767)?;
        let count = fields.int()?;
        ensure!(count <= fields.rest().len(), "Invalid tag count");
        string(key, &mut output);
        varint(count, &mut output);
        let registry = match key {
            "minecraft:block" => Some(Registry::Block),
            "minecraft:item" => Some(Registry::Item),
            "minecraft:entity_type" => Some(Registry::Entity),
            _ => None,
        };
        for _ in 0..count {
            let name = fields.string(32767)?;
            let entries = fields.int()?;
            ensure!(entries <= fields.rest().len(), "Invalid tag entry count");
            string(name, &mut output);
            if let Some(registry) = registry {
                let mut ids = Vec::with_capacity(entries);
                for _ in 0..entries {
                    let id = fields.int()?;
                    let mapped = target.registry_id(registry, Flow::Clientbound, id);
                    changed |= mapped != Some(id);
                    ids.extend(mapped);
                }
                varint(ids.len(), &mut output);
                for id in ids {
                    varint(id, &mut output);
                }
            } else {
                let start = fields.rest();
                for _ in 0..entries {
                    fields.int()?;
                }
                varint(entries, &mut output);
                output.extend_from_slice(&start[..start.len() - fields.rest().len()]);
            }
        }
    }
    fields.finish()?;
    if target >= Target::Java264
        && let Some(completed) = java264::tags::fill_missing(&output)?
    {
        return Ok(Some(completed));
    }
    Ok(changed.then_some(output))
}
