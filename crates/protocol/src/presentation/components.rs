use anyhow::{Result, ensure};
use harness_ui::{Component, Text};

pub(super) fn utf(value: &str, out: &mut Vec<u8>) -> Result<()> {
    out.extend_from_slice(&u16::try_from(value.len())?.to_be_bytes());
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

pub(super) fn named(key: &str, value: &str, out: &mut Vec<u8>) -> Result<()> {
    out.push(8);
    utf(key, out)?;
    utf(value, out)
}

fn children(key: &str, list: &[Text], depth: usize, out: &mut Vec<u8>) -> Result<()> {
    if list.is_empty() {
        return Ok(());
    }
    ensure!(list.len() <= 512, "Excessive text children");
    out.push(9);
    utf(key, out)?;
    out.push(10);
    out.extend_from_slice(&(list.len() as i32).to_be_bytes());
    for child in list {
        write(child, depth + 1, out)?;
    }
    Ok(())
}

fn rich(value: &Component, depth: usize, out: &mut Vec<u8>) -> Result<()> {
    if let Some(key) = &value.translate {
        named("translate", key, out)?;
        children("with", &value.with, depth, out)?;
    } else if let Some(key) = &value.keybind {
        named("keybind", key, out)?;
    } else {
        named("text", &value.text, out)?;
    }
    for (field, text) in [("color", &value.color), ("font", &value.font)] {
        if let Some(text) = text {
            named(field, text, out)?;
        }
    }
    for (field, value) in [
        ("bold", value.bold),
        ("italic", value.italic),
        ("underlined", value.underlined),
        ("strikethrough", value.strikethrough),
        ("obfuscated", value.obfuscated),
    ] {
        if let Some(flag) = value {
            out.push(1);
            utf(field, out)?;
            out.push(u8::from(flag));
        }
    }
    if let Some(click) = &value.click {
        ensure!(
            matches!(
                click.action.as_str(),
                "run_command"
                    | "suggest_command"
                    | "copy_to_clipboard"
                    | "open_url"
                    | "change_page"
            ),
            "Unsupported text action"
        );
        if click.action == "open_url" {
            ensure!(
                click.value.starts_with("https://") || click.value.starts_with("http://"),
                "Expected an HTTP URL"
            );
        }
        out.push(10);
        utf("clickEvent", out)?;
        named("action", &click.action, out)?;
        named("value", &click.value, out)?;
        out.push(0);
    }
    if let Some(hover) = &value.hover {
        out.push(10);
        utf("hoverEvent", out)?;
        named("action", "show_text", out)?;
        out.push(10);
        utf("contents", out)?;
        write(hover, depth + 1, out)?;
        out.push(0);
    }
    children("extra", &value.extra, depth, out)
}

fn write(text: &Text, depth: usize, out: &mut Vec<u8>) -> Result<()> {
    ensure!(
        depth <= 12 && out.len() <= 65536,
        "Text component limit exceeded"
    );
    match text {
        Text::Plain(text) => named("text", text, out)?,
        Text::Mini(template) => rich(&template.render()?, depth, out)?,
        Text::Rich(value) => rich(value, depth, out)?,
    }
    out.push(0);
    Ok(())
}

pub fn component(text: &Text, out: &mut Vec<u8>) -> Result<()> {
    if let Text::Plain(value) = text {
        out.push(8);
        return utf(value, out);
    }
    out.push(10);
    write(text, 0, out)
}
