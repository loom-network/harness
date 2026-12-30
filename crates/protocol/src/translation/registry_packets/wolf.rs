use super::{Fields, Result, ensure, nbt, tagged_string, utf};
use anyhow::Context;

pub(super) fn with_adult_assets(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    rewrite(fields, output, false)
}

pub(super) fn with_baby_assets(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    rewrite(fields, output, true)
}

fn rewrite(fields: &mut Fields<'_>, output: &mut Vec<u8>, include_babies: bool) -> Result<()> {
    ensure!(fields.byte()? == 10, "Expected a wolf variant compound");
    output.push(10);
    let mut assets = [None; 3];
    let mut has_baby_assets = false;
    loop {
        let input = fields.rest();
        let tag = fields.byte()?;
        if tag == 0 {
            break;
        }
        let name = nbt::name(fields)?;
        let value = nbt::child(fields, tag)?;
        let asset_index = match name {
            b"wild_texture" => 0,
            b"tame_texture" => 1,
            b"angry_texture" => 2,
            b"biomes" => continue,
            _ => {
                has_baby_assets |= name == b"baby_assets" && tag == 10;
                output.extend_from_slice(&input[..input.len() - fields.rest().len()]);
                continue;
            }
        };
        ensure!(tag == 8, "Expected a wolf texture ID");
        assets[asset_index] = Some(value);
    }
    write_assets("assets", assets, output, false)?;
    if include_babies && !has_baby_assets {
        write_assets("baby_assets", assets, output, true)?;
    }
    output.push(0);
    Ok(())
}

fn write_assets(
    skin: &str,
    assets: [Option<&[u8]>; 3],
    output: &mut Vec<u8>,
    baby: bool,
) -> Result<()> {
    output.push(10);
    utf(skin, output);
    for (name, asset) in ["wild", "tame", "angry"].into_iter().zip(assets) {
        let asset = asset.with_context(|| format!("Missing wolf texture {name}"))?;
        let identifier = std::str::from_utf8(nbt::name(&mut Fields::new(asset))?)?;
        if baby && identifier.starts_with("minecraft:entity/wolf/wolf") {
            tagged_string(name, &format!("{identifier}_baby"), output);
        } else {
            tagged_string(name, identifier, output);
        }
    }
    output.push(0);
    Ok(())
}
