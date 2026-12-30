//! MiniMessage formatting for the protocol-compatible component subset.
mod color;
mod tags;

use crate::{Component, Text};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub mini: String,
    #[serde(default)]
    pub placeholders: BTreeMap<String, String>,
}

struct Frame {
    name: String,
    component: Component,
    gradient: Option<Vec<[u8; 3]>>,
}

impl Frame {
    fn root() -> Self {
        Self {
            name: String::new(),
            component: Component::default(),
            gradient: None,
        }
    }

    fn finish(mut self) -> Result<Text> {
        if let Some(colors) = self.gradient {
            color::paint(&mut self.component, &colors)?;
        }
        Ok(Text::Rich(Box::new(self.component)))
    }
}

fn close(stack: &mut Vec<Frame>) -> Result<()> {
    let child = stack.pop().unwrap().finish()?;
    stack.last_mut().unwrap().component.extra.push(child);
    Ok(())
}

fn flush(stack: &mut [Frame], buffer: &mut String) {
    if !buffer.is_empty() {
        stack
            .last_mut()
            .unwrap()
            .component
            .extra
            .push(Text::Plain(std::mem::take(buffer)));
    }
}

fn tag_end(input: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in input.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
        } else if c == '>' {
            return Some(index);
        } else if c == '<' {
            return None;
        }
    }
    None
}

impl Template {
    pub fn render(&self) -> Result<Component> {
        ensure!(
            self.mini.len() <= 8192 && self.placeholders.len() <= 64,
            "MiniMessage too large"
        );
        let mut stack = vec![Frame::root()];
        let mut buffer = String::new();
        let mut remaining = self.mini.as_str();
        let mut count = 0;
        while let Some(c) = remaining.chars().next() {
            remaining = &remaining[c.len_utf8()..];
            if c == '\\' && remaining.starts_with(['<', '\\']) {
                buffer.push(remaining.chars().next().unwrap());
                remaining = &remaining[1..];
                continue;
            }
            if c != '<' {
                buffer.push(c);
                continue;
            }
            let Some(end) = tag_end(remaining) else {
                buffer.push('<');
                continue;
            };
            let tag = &remaining[..end];
            remaining = &remaining[end + 1..];
            count += 1;
            ensure!(
                count <= 256 && stack.len() <= 10,
                "MiniMessage nesting limit"
            );
            let name = tag
                .split(':')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if let Some(name) = name.strip_prefix('/') {
                if let Some(index) = stack.iter().rposition(|frame| frame.name == name)
                    && index > 0
                {
                    flush(&mut stack, &mut buffer);
                    while stack.len() > index {
                        close(&mut stack)?;
                    }
                    continue;
                }
            } else if name == "reset" {
                flush(&mut stack, &mut buffer);
                while stack.len() > 1 {
                    close(&mut stack)?;
                }
                continue;
            } else if matches!(name.as_str(), "br" | "newline") {
                buffer.push('\n');
                continue;
            } else if let Some(value) = self.placeholders.get(&name) {
                // Insert a literal leaf. User input is never parsed as markup.
                flush(&mut stack, &mut buffer);
                stack
                    .last_mut()
                    .unwrap()
                    .component
                    .extra
                    .push(Text::Plain(value.clone()));
                continue;
            } else if let Some(mut frame) = tags::parse(&name, tag)? {
                if let Some(action) = &mut frame.component.click
                    && matches!(action.action.as_str(), "run_command" | "suggest_command")
                {
                    for (key, value) in &self.placeholders {
                        if !value.is_empty()
                            && value.len() <= 64
                            && value
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                        {
                            action.value = action.value.replace(&format!("<{key}>"), value);
                        }
                    }
                }
                flush(&mut stack, &mut buffer);
                if frame.component.keybind.is_some() || frame.component.translate.is_some() {
                    stack
                        .last_mut()
                        .unwrap()
                        .component
                        .extra
                        .push(frame.finish()?);
                } else {
                    stack.push(frame);
                }
                continue;
            }
            buffer.push('<');
            buffer.push_str(tag);
            buffer.push('>');
        }
        flush(&mut stack, &mut buffer);
        while stack.len() > 1 {
            close(&mut stack)?;
        }
        Ok(stack.pop().unwrap().component)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatted_names_remain_literal() {
        let template = Template {
            mini: "<gold><bold>Hello <player></bold></gold>".into(),
            placeholders: BTreeMap::from([("player".into(), "<red>literal".into())]),
        };
        let result = template.render().unwrap();
        let Text::Rich(gold) = &result.extra[0] else {
            panic!()
        };
        assert_eq!(gold.color.as_deref(), Some("gold"));
        let Text::Rich(bold) = &gold.extra[0] else {
            panic!()
        };
        assert_eq!(bold.bold, Some(true));
        assert_eq!(bold.extra[1], Text::Plain("<red>literal".into()));
    }
}
