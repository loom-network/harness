use crate::{Component, Text};
use anyhow::{Result, ensure};

pub const COLORS: [(&str, u32); 16] = [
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

pub fn rgb(name: &str) -> Option<[u8; 3]> {
    let value = if let Some(hex) = name.strip_prefix('#') {
        if hex.len() != 6 {
            return None;
        }
        u32::from_str_radix(hex, 16).ok()?
    } else {
        COLORS.iter().find(|(key, _)| *key == name)?.1
    };
    let [_, r, g, b] = value.to_be_bytes();
    Some([r, g, b])
}

fn count(value: &Component) -> usize {
    value.text.chars().count()
        + value
            .extra
            .iter()
            .map(|child| match child {
                Text::Plain(text) => text.chars().count(),
                Text::Rich(rich) => count(rich),
                Text::Mini(_) => 0,
            })
            .sum::<usize>()
}

fn shade(colors: &[[u8; 3]], index: usize, total: usize) -> String {
    let progress = index as f64 / total.saturating_sub(1).max(1) as f64 * (colors.len() - 1) as f64;
    let base = (progress as usize).min(colors.len() - 2);
    let mix = progress - base as f64;
    let rgb = std::array::from_fn::<_, 3, _>(|i| {
        (f64::from(colors[base][i]) * (1.0 - mix) + f64::from(colors[base + 1][i]) * mix).round()
            as u8
    });
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn visit(component: &mut Component, colors: &[[u8; 3]], index: &mut usize, total: usize) {
    let mut replaced = Vec::new();
    for text in std::mem::take(&mut component.extra) {
        match text {
            Text::Plain(string) => {
                for c in string.chars() {
                    let leaf = Component {
                        text: c.to_string(),
                        color: Some(shade(colors, *index, total)),
                        ..Component::default()
                    };
                    replaced.push(Text::Rich(Box::new(leaf)));
                    *index += 1;
                }
            }
            Text::Rich(mut child) => {
                if child.color.is_some() {
                    *index += count(&child);
                } else {
                    visit(&mut child, colors, index, total);
                }
                replaced.push(Text::Rich(child));
            }
            Text::Mini(_) => replaced.push(text),
        }
    }
    component.extra = replaced;
}

pub fn paint(component: &mut Component, colors: &[[u8; 3]]) -> Result<()> {
    let total = count(component);
    ensure!(
        total <= 512 && (2..=16).contains(&colors.len()),
        "Invalid MiniMessage gradient"
    );
    visit(component, colors, &mut 0, total);
    Ok(())
}
