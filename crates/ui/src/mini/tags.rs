use super::{Frame, color};
use crate::{Action, Text};
use anyhow::{Result, ensure};

fn arguments(raw: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut quote = None;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            escaped = false;
            part.push(c);
        } else if c == '\\' {
            escaped = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                part.push(c);
            }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
        } else if c == ':' {
            parts.push(std::mem::take(&mut part));
        } else {
            part.push(c);
        }
    }
    parts.push(part);
    parts
}

pub(super) fn parse(name: &str, source: &str) -> Result<Option<Frame>> {
    let mut frame = Frame::root();
    frame.name = name.into();
    let args = arguments(source);
    let value = args.get(1).map(String::as_str).unwrap_or_default();
    let enabled = !name.starts_with('!') && value != "false";
    let component = &mut frame.component;
    match name.trim_start_matches('!') {
        "bold" | "b" => component.bold = Some(enabled),
        "italic" | "i" | "em" => component.italic = Some(enabled),
        "underlined" | "u" => component.underlined = Some(enabled),
        "strikethrough" | "st" => component.strikethrough = Some(enabled),
        "obfuscated" | "obf" => component.obfuscated = Some(enabled),
        "font" => component.font = Some(args[1..].join(":")),
        "key" | "keybind" => component.keybind = Some(value.into()),
        "lang" | "translate" | "tr" => {
            component.translate = Some(value.into());
            component.with = args.iter().skip(2).cloned().map(Text::Plain).collect();
        }
        "click" if args.len() >= 3 => {
            component.click = Some(Action {
                action: value.into(),
                value: args[2..].join(":"),
            });
        }
        "hover" if value == "show_text" && args.len() >= 3 => {
            component.hover = Some(Text::Mini(super::Template {
                mini: args[2..].join(":"),
                placeholders: Default::default(),
            }));
        }
        "gradient" => {
            let mut stops = Vec::new();
            for stop in &args[1..] {
                if let Some(rgb) = color::rgb(stop) {
                    stops.push(rgb);
                } else {
                    return Ok(None);
                }
            }
            ensure!(stops.len() >= 2, "Expected two gradient colors");
            frame.gradient = Some(stops);
        }
        "rainbow" => {
            frame.gradient = Some(vec![
                [255, 0, 0],
                [255, 255, 0],
                [0, 255, 0],
                [0, 255, 255],
                [0, 0, 255],
                [255, 0, 255],
                [255, 0, 0],
            ])
        }
        "color" | "c" | "colour" if color::rgb(value).is_some() => {
            component.color = Some(value.into())
        }
        other if color::rgb(other).is_some() => component.color = Some(other.into()),
        _ => return Ok(None),
    }
    Ok(Some(frame))
}
