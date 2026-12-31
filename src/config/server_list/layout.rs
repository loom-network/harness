use harness_ui::{Component, Text, mini::Template};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Style {
    pub(super) color: Option<String>,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underlined: bool,
    pub(super) strikethrough: bool,
    pub(super) obfuscated: bool,
}

pub(super) struct Span {
    pub(super) text: String,
    pub(super) style: Style,
}

impl Span {
    pub(super) fn plain(text: String) -> Self {
        Self {
            text,
            style: Style::default(),
        }
    }

    pub(super) fn preview(self) -> Value {
        let pixels = width(std::slice::from_ref(&self));
        let mut value = self.json();
        value["pixels"] = json!(pixels);
        value
    }

    pub(super) fn json(self) -> Value {
        let style = self.style;
        let mut value = json!({
            "text":self.text, "bold":style.bold,"italic":style.italic,"underlined":style.underlined,
            "strikethrough":style.strikethrough,"obfuscated":style.obfuscated
        });
        if let Some(color) = style.color {
            value["color"] = json!(color);
        }
        value
    }
}

fn flatten(node: Component, parent: &Style, spans: &mut Vec<Span>) {
    let style = Style {
        color: node.color.or_else(|| parent.color.clone()),
        bold: node.bold.unwrap_or(parent.bold),
        italic: node.italic.unwrap_or(parent.italic),
        underlined: node.underlined.unwrap_or(parent.underlined),
        strikethrough: node.strikethrough.unwrap_or(parent.strikethrough),
        obfuscated: node.obfuscated.unwrap_or(parent.obfuscated),
    };
    if !node.text.is_empty() {
        spans.push(Span {
            text: node.text,
            style: style.clone(),
        });
    }
    for child in node.extra {
        match child {
            Text::Plain(text) => spans.push(Span {
                text,
                style: style.clone(),
            }),
            Text::Rich(node) => flatten(*node, &style, spans),
            Text::Mini(_) => {}
        }
    }
}

pub(super) fn spans(input: String) -> anyhow::Result<Vec<Span>> {
    let mut spans = Vec::new();
    flatten(
        Template {
            mini: input,
            placeholders: BTreeMap::new(),
        }
        .render()?,
        &Style::default(),
        &mut spans,
    );
    anyhow::ensure!(
        spans
            .iter()
            .all(|span| !span.text.chars().any(|c| c.is_control() || c == '§')),
        "Keep each line on one row and use MiniMessage tags for formatting."
    );
    Ok(spans)
}

fn advance(c: char, bold: bool) -> usize {
    let width = match c {
        ' ' | 'I' | '[' | ']' | 't' | '"' => 4,
        '!' | '\'' | ',' | '.' | ':' | ';' | 'i' | '|' => 2,
        '`' | 'l' => 3,
        '(' | ')' | '<' | '>' | 'f' | 'k' | '{' | '}' => 5,
        '@' | '~' => 7,
        _ => 6,
    };
    width + usize::from(bold && c != ' ')
}

pub(super) fn width(spans: &[Span]) -> usize {
    spans
        .iter()
        .map(|span| {
            span.text
                .chars()
                .map(|c| advance(c, span.style.bold))
                .sum::<usize>()
        })
        .sum()
}

pub(super) fn clip(spans: &mut Vec<Span>, width: usize) {
    let mut remaining = width;
    spans.retain_mut(|span| {
        let mut end = 0;
        for (index, c) in span.text.char_indices() {
            let advance = advance(c, span.style.bold);
            if advance > remaining {
                remaining = 0;
                break;
            }
            remaining -= advance;
            end = index + c.len_utf8();
        }
        span.text.truncate(end);
        end != 0
    });
}

pub(super) fn compose(mut columns: [Vec<Span>; 3], area: usize) -> Vec<Span> {
    let [left, center, right] = columns.each_mut();
    let gap = 4;
    if width(center) != 0 && (width(left) != 0 || width(right) != 0) {
        clip(center, area / 2);
        let side = (area - width(center)) / 2;
        clip(left, side.saturating_sub(gap));
        clip(right, side.saturating_sub(gap));
    } else if width(left) != 0 && width(right) != 0 {
        clip(right, area.saturating_sub(width(left).min(area / 2) + gap));
        clip(left, area.saturating_sub(width(right) + gap));
    } else {
        for spans in &mut columns {
            clip(spans, area);
        }
    }
    let mut result = Vec::new();
    let mut occupied = 0;
    for (index, spans) in columns.into_iter().enumerate() {
        let measured = width(&spans);
        if measured == 0 {
            continue;
        }
        let start = index * (area - measured) / 2;
        let spaces = start.saturating_sub(occupied) / 4;
        if spaces > 0 {
            result.push(Span {
                text: " ".repeat(spaces),
                style: Style::default(),
            });
        }
        occupied += spaces * 4 + measured;
        result.extend(spans);
    }
    result
}
