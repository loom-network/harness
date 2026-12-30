use crate::packet::Fields;
use crate::translation::{nbt, registry_packets::utf};
use anyhow::{Result, ensure};

pub(in crate::translation) fn biome(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    begin_compound(fields, output)?;
    let mut attributes = Vec::new();
    while let Some(field) = Field::read(fields)? {
        if field.key == b"effects" && field.kind == 10 {
            header(10, "effects", output);
            effects(&mut Fields::new(field.value), output, &mut attributes)?;
        } else {
            output.extend(field.encoded);
        }
    }
    if !attributes.is_empty() {
        header(10, "attributes", output);
        output.extend(attributes);
        output.push(0);
    }
    output.push(0);
    Ok(())
}

fn effects(fields: &mut Fields<'_>, output: &mut Vec<u8>, attributes: &mut Vec<u8>) -> Result<()> {
    let mut sounds = Vec::new();
    while let Some(field) = Field::read(fields)? {
        match field.key {
            b"sky_color" => field.rename("visual/sky_color", attributes),
            b"fog_color" => field.rename("visual/fog_color", attributes),
            b"water_fog_color" => field.rename("visual/water_fog_color", attributes),
            b"ambient_sound" => field.rename("loop", &mut sounds),
            b"mood_sound" => field.rename("mood", &mut sounds),
            b"additions_sound" => field.rename("additions", &mut sounds),
            b"music" if field.kind == 10 => {
                header(10, "audio/background_music", attributes);
                field.rename("default", attributes);
                attributes.push(0);
            }
            b"particle" if field.kind == 10 => particles(field.value, attributes)?,
            _ => output.extend(field.encoded),
        }
    }
    fields.finish()?;
    if !sounds.is_empty() {
        header(10, "audio/ambient_sounds", attributes);
        attributes.extend(sounds);
        attributes.push(0);
    }
    output.push(0);
    Ok(())
}

fn particles(value: &[u8], attributes: &mut Vec<u8>) -> Result<()> {
    header(9, "visual/ambient_particles", attributes);
    attributes.extend([10, 0, 0, 0, 1]);
    let mut fields = Fields::new(value);
    while let Some(field) = Field::read(&mut fields)? {
        if field.key == b"options" {
            field.rename("particle", attributes);
        } else {
            attributes.extend(field.encoded);
        }
    }
    attributes.push(0);
    fields.finish()
}

pub(in crate::translation) fn dimension(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<()> {
    dimension_type(fields, output, false)
}

pub(in crate::translation) fn dimension_with_clock(
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<()> {
    dimension_type(fields, output, true)
}

fn dimension_type(fields: &mut Fields<'_>, output: &mut Vec<u8>, clock: bool) -> Result<()> {
    begin_compound(fields, output)?;
    let mut realm = b"minecraft:overworld".as_slice();
    let mut attributes = Vec::new();
    while let Some(field) = Field::read(fields)? {
        match (field.key, field.kind) {
            (b"effects", 8) => realm = nbt::name(&mut Fields::new(field.value))?,
            (b"fixed_time", 4) => {
                header(1, "has_fixed_time", output);
                output.push(1);
            }
            (b"cloud_height", _) => field.rename("visual/cloud_height", &mut attributes),
            (b"has_raids", 1) => field.rename("gameplay/can_start_raid", &mut attributes),
            (b"respawn_anchor_works", 1) => {
                field.rename("gameplay/respawn_anchor_works", &mut attributes)
            }
            (b"piglin_safe", 1) => {
                header(1, "gameplay/piglins_zombify", &mut attributes);
                attributes.push(u8::from(field.value == [0]));
            }
            (b"ultrawarm", 1) => {
                field.rename("gameplay/water_evaporates", &mut attributes);
                field.rename("gameplay/fast_lava", &mut attributes);
            }
            _ => output.extend(field.encoded),
        }
    }
    match realm {
        b"minecraft:the_nether" => {
            tag_string("skybox", "none", output);
            tag_string("cardinal_light", "nether", output);
        }
        b"minecraft:the_end" => {
            tag_string("skybox", "end", output);
            if clock {
                tag_string("default_clock", "minecraft:the_end", output);
            }
        }
        _ => {
            if clock {
                tag_string("default_clock", "minecraft:overworld", output);
            }
            header(9, "timelines", output);
            output.extend([8, 0, 0, 0, 3]);
            for entry in [
                "minecraft:day",
                "minecraft:moon",
                "minecraft:villager_schedule",
            ] {
                utf(entry, output);
            }
            tag_string("visual/cloud_color", "#ccffffff", &mut attributes);
        }
    }
    if clock {
        header(1, "has_ender_dragon_fight", output);
        output.push(u8::from(realm == b"minecraft:the_end"));
    }
    if !attributes.is_empty() {
        header(10, "attributes", output);
        output.extend(attributes);
        output.push(0);
    }
    output.push(0);
    Ok(())
}

fn begin_compound(fields: &mut Fields<'_>, output: &mut Vec<u8>) -> Result<()> {
    ensure!(fields.byte()? == 10, "Expected registry entry compound");
    output.push(10);
    Ok(())
}

fn header(kind: u8, key: &str, output: &mut Vec<u8>) {
    output.push(kind);
    utf(key, output);
}

fn tag_string(key: &str, value: &str, output: &mut Vec<u8>) {
    header(8, key, output);
    utf(value, output);
}

struct Field<'a> {
    kind: u8,
    key: &'a [u8],
    value: &'a [u8],
    encoded: &'a [u8],
}

impl<'a> Field<'a> {
    fn read(fields: &mut Fields<'a>) -> Result<Option<Self>> {
        let input = fields.rest();
        let kind = fields.byte()?;
        if kind == 0 {
            return Ok(None);
        }
        let key = nbt::name(fields)?;
        let value = nbt::child(fields, kind)?;
        let encoded = &input[..input.len() - fields.rest().len()];
        Ok(Some(Self {
            kind,
            key,
            value,
            encoded,
        }))
    }

    fn rename(&self, key: &str, output: &mut Vec<u8>) {
        header(self.kind, key, output);
        output.extend_from_slice(self.value);
    }
}

#[test]
fn moves_legacy_biome_effects_to_environment_attributes() -> Result<()> {
    let mut input = vec![10];
    header(10, "effects", &mut input);
    for (key, color) in [("fog_color", 0x00c0d8ff_i32), ("water_color", 0x003f76e4)] {
        header(3, key, &mut input);
        input.extend(color.to_be_bytes());
    }
    input.extend([0, 0]);
    let mut output = Vec::new();
    biome(&mut Fields::new(&input), &mut output)?;

    let mut fields = Fields::new(&output);
    assert_eq!(fields.byte()?, 10);
    let effects = Field::read(&mut fields)?.expect("biome effects");
    assert_eq!(effects.key, b"effects");
    let water = Field::read(&mut Fields::new(effects.value))?.expect("water color");
    assert_eq!(water.key, b"water_color");
    let attributes = Field::read(&mut fields)?.expect("environment attributes");
    let fog = Field::read(&mut Fields::new(attributes.value))?.expect("fog color");
    assert_eq!(fog.key, b"visual/fog_color");
    assert_eq!(fog.value, 0x00c0d8ff_i32.to_be_bytes());
    assert!(Field::read(&mut fields)?.is_none());
    fields.finish()
}
