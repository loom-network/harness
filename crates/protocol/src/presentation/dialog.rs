use super::{
    component,
    components::{named, utf},
};
use crate::packet::{Fields, MAX_PACKET};
use anyhow::{Result, ensure};
use harness_ui::{
    Text,
    form::{Field, Form, Input, Values},
};
use uuid::Uuid;

const fn supports_dialogs(protocol: u32) -> bool {
    matches!(protocol, 771..=775)
}

fn label(key: &str, text: &Text, packet: &mut Vec<u8>) -> Result<()> {
    let mut data = Vec::new();
    component(text, &mut data)?;
    packet.push(data[0]);
    utf(key, packet)?;
    packet.extend(&data[1..]);
    Ok(())
}

fn control(field: &Field, packet: &mut Vec<u8>) -> Result<()> {
    named("key", &field.name, packet)?;
    label("label", &field.label, packet)?;
    match &field.input {
        Input::Text { max, .. }
        | Input::Anvil { max, .. }
        | Input::Sign { max, .. }
        | Input::Book { max, .. } => {
            named("type", "minecraft:text", packet)?;
            packet.push(3);
            utf("max_length", packet)?;
            packet.extend((*max as i32).to_be_bytes());
        }
        Input::Toggle => named("type", "minecraft:boolean", packet)?,
        Input::Choice { options } | Input::Dropdown { options } | Input::Clickable { options } => {
            named("type", "minecraft:single_option", packet)?;
            packet.push(9);
            utf("options", packet)?;
            packet.push(8);
            packet.extend((options.len() as i32).to_be_bytes());
            for choice in options {
                utf(choice, packet)?;
            }
        }
        Input::Slider { min, max, .. } | Input::Number { min, max } => {
            named("type", "minecraft:number_range", packet)?;
            for (key, value) in [("start", min), ("end", max), ("initial", min)] {
                packet.push(5);
                utf(key, packet)?;
                packet.extend((*value as f32).to_be_bytes());
            }
            if let Input::Slider { step, .. } = &field.input {
                packet.push(5);
                utf("step", packet)?;
                packet.extend((*step as f32).to_be_bytes());
            }
        }
    }
    packet.push(0);
    Ok(())
}

fn action(key: &str, label: &str, kind: &str, id: &str, packet: &mut Vec<u8>) -> Result<()> {
    packet.push(10);
    utf(key, packet)?;
    named("label", label, packet)?;
    packet.push(10);
    utf("action", packet)?;
    named("type", kind, packet)?;
    named("id", id, packet)?;
    packet.extend([0, 0]);
    Ok(())
}

/// Inline dialog registry entry for the 1.21.6 client. Conditional fields need a staged renderer.
pub fn dialog(protocol: u32, form: &Form, token: Uuid) -> Result<Option<Vec<u8>>> {
    form.validate()?;
    if !supports_dialogs(protocol)
        || form.fields.iter().any(|f| {
            f.when.is_some()
                || !f
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
    {
        return Ok(None);
    }
    let mut packet = vec![0x85, 0x01, 0, 10];
    named("type", "minecraft:confirmation", &mut packet)?;
    label("title", &form.title, &mut packet)?;
    packet.push(9);
    utf("inputs", &mut packet)?;
    packet.push(10);
    packet.extend((form.fields.len() as i32).to_be_bytes());
    for field in &form.fields {
        control(field, &mut packet)?;
    }
    action(
        "yes",
        "Submit",
        "minecraft:dynamic/custom",
        &format!("harness:submit/{token}"),
        &mut packet,
    )?;
    action(
        "no",
        "Cancel",
        "minecraft:custom",
        &format!("harness:cancel/{token}"),
        &mut packet,
    )?;
    packet.push(0);
    Ok(Some(packet))
}

pub fn clear_dialog(protocol: u32) -> Option<[u8; 2]> {
    supports_dialogs(protocol).then_some([0x84, 0x01])
}

fn nbt_string<'a>(fields: &mut Fields<'a>) -> Result<&'a str> {
    let size = u16::from_be_bytes(fields.take(2)?.try_into()?);
    Ok(std::str::from_utf8(fields.take(size.into())?)?)
}

pub fn dialog_response(
    protocol: u32,
    form: &Form,
    token: Uuid,
    packet: &[u8],
) -> Result<Option<Values>> {
    ensure!(
        supports_dialogs(protocol) && packet.first() == Some(&0x41),
        "Invalid dialog response"
    );
    let mut fields = Fields::new(&packet[1..]);
    let id = fields.string(128)?;
    let payload = fields.blob(MAX_PACKET)?;
    fields.finish()?;
    if id == format!("harness:cancel/{token}") {
        ensure!(payload == [0], "Unexpected cancel payload");
        return Ok(None);
    }
    ensure!(
        id == format!("harness:submit/{token}"),
        "Invalid dialog token"
    );
    let mut fields = Fields::new(payload);
    ensure!(fields.byte()? == 10, "Expected dialog input compound");
    let mut results = Values::new();
    loop {
        let kind = fields.byte()?;
        if kind == 0 {
            break;
        }
        let key = nbt_string(&mut fields)?;
        let field = form
            .fields
            .iter()
            .find(|f| f.name == key)
            .ok_or_else(|| anyhow::anyhow!("Unknown field"))?;
        let value = match kind {
            1 => match fields.byte()? {
                0 => "false".to_owned(),
                1 => "true".to_owned(),
                _ => anyhow::bail!("Bad boolean"),
            },
            5 => f32::from_be_bytes(fields.take(4)?.try_into()?).to_string(),
            8 => nbt_string(&mut fields)?.to_owned(),
            _ => anyhow::bail!("Invalid field type"),
        };
        ensure!(
            results
                .insert(key.to_owned(), field.input.parse(&value)?)
                .is_none(),
            "Duplicate field"
        );
    }
    fields.finish()?;
    ensure!(results.len() == form.fields.len(), "Incomplete form");
    Ok(Some(results))
}

#[test]
fn native_dialog_accepts_matching_token_only() {
    let form: Form =
        serde_json::from_value(serde_json::json!({"id":"question","title":"Test","fields":[
            {"name":"enabled","label":"Enabled","input":{"type":"toggle"}}
        ]}))
        .unwrap();
    let token = Uuid::new_v4();
    assert!(dialog(767, &form, token).unwrap().is_none());
    let data = dialog(771, &form, token).unwrap().unwrap();
    assert_eq!(&data[..4], &[0x85, 1, 0, 10]);
    let mut result = vec![0x41];
    crate::packet::string(&format!("harness:submit/{token}"), &mut result);
    // The vanilla client encloses the anonymous NBT in a byte array.
    result.extend([13, 10, 1, 0, 7]);
    result.extend(b"enabled");
    result.extend([1, 0]);
    let values = dialog_response(771, &form, token, &result)
        .unwrap()
        .unwrap();
    assert_eq!(values["enabled"], harness_ui::form::Value::Bool(true));
    assert!(dialog_response(771, &form, Uuid::new_v4(), &result).is_err());
    result.push(0);
    assert!(dialog_response(771, &form, token, &result).is_err());

    let mut cancel = vec![0x41];
    crate::packet::string(&format!("harness:cancel/{token}"), &mut cancel);
    cancel.extend([1, 0]);
    assert!(
        dialog_response(771, &form, token, &cancel)
            .unwrap()
            .is_none()
    );
}
