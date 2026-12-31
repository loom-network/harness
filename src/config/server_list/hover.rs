use super::layout::{Span, Style};
use serde_json::Value;

const COLORS: [(&str, u32); 16] = [
    ("black", 0x000000),
    ("dark_blue", 0x0000aa),
    ("dark_green", 0x00aa00),
    ("dark_aqua", 0x00aaaa),
    ("dark_red", 0xaa0000),
    ("dark_purple", 0xaa00aa),
    ("gold", 0xffaa00),
    ("gray", 0xaaaaaa),
    ("dark_gray", 0x555555),
    ("blue", 0x5555ff),
    ("green", 0x55ff55),
    ("aqua", 0x55ffff),
    ("red", 0xff5555),
    ("light_purple", 0xff55ff),
    ("yellow", 0xffff55),
    ("white", 0xffffff),
];

fn color_code(color: &str) -> Option<char> {
    let index = if let Some(hex) = color.strip_prefix('#') {
        let rgb = u32::from_str_radix(hex, 16).ok()?;
        COLORS
            .iter()
            .enumerate()
            .min_by_key(|(_, (_, other))| {
                [0, 8, 16]
                    .into_iter()
                    .map(|shift| {
                        let a = ((rgb >> shift) & 255) as i32;
                        let b = ((other >> shift) & 255) as i32;
                        (a - b).pow(2)
                    })
                    .sum::<i32>()
            })?
            .0
    } else {
        COLORS.iter().position(|(name, _)| *name == color)?
    };
    char::from_digit(index as u32, 16)
}

fn append_style(out: &mut String, style: &Style) {
    out.push('§');
    out.push(style.color.as_deref().and_then(color_code).unwrap_or('r'));
    for (enabled, code) in [
        (style.obfuscated, 'k'),
        (style.bold, 'l'),
        (style.strikethrough, 'm'),
        (style.underlined, 'n'),
        (style.italic, 'o'),
    ] {
        if enabled {
            out.push('§');
            out.push(code);
        }
    }
}

pub(super) fn legacy(spans: Vec<Span>, area: usize) -> String {
    let trailing = area.saturating_sub(super::layout::width(&spans)) / 4;
    let mut out = String::new();
    let mut last = Style::default();
    for span in spans {
        if span.style != last {
            append_style(&mut out, &span.style);
            last = span.style;
        }
        out.push_str(&span.text);
    }
    if trailing > 0 {
        if last != Style::default() {
            out.push_str("§r");
        }
        out.push_str(&" ".repeat(trailing));
    }
    out
}

pub(super) fn preview(mut span: Span) -> Value {
    span.style.color = span
        .style
        .color
        .as_deref()
        .and_then(color_code)
        .map(|code| {
            let index = code.to_digit(16).expect("legacy color code") as usize;
            format!("#{:06x}", COLORS[index].1)
        });
    span.preview()
}
