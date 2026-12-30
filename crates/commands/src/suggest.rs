use crate::parse::match_node;
use crate::{Argument, Context, Dispatcher, Node};
use std::collections::BTreeSet;

#[derive(Debug, Default, PartialEq)]
pub struct Suggestions {
    pub start: usize,
    pub length: usize,
    pub values: Vec<String>,
}

fn candidates<'a>(node: &'a Node, context: &'a Context) -> Vec<&'a str> {
    if node.argument.is_some()
        && let Some(values) = context.suggestions.get(&node.name)
    {
        return values.iter().map(String::as_str).collect();
    }
    match &node.argument {
        None => vec![&node.name],
        Some(Argument::Bool) => vec!["false", "true"],
        Some(Argument::Choice { values }) => values.iter().map(String::as_str).collect(),
        Some(Argument::Player) => context
            .players
            .keys()
            .map(String::as_str)
            .chain(["@s"])
            .collect(),
        Some(Argument::Players) => context
            .players
            .keys()
            .map(String::as_str)
            .chain(["@a", "@s"])
            .collect(),
        Some(Argument::Server) => context.servers.iter().map(String::as_str).collect(),
        Some(Argument::Mode) => context.modes.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    }
}

fn matches(text: &str, prefix: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let prefix = prefix.to_ascii_lowercase();
    text.starts_with(&prefix)
        || text
            .split('_')
            .skip(1)
            .any(|suffix| suffix.starts_with(&prefix))
}

impl Dispatcher {
    pub fn suggest(&self, line: &str, context: &Context) -> Suggestions {
        let mut cursor = usize::from(line.starts_with('/'));
        let mut nodes: Vec<_> = self.roots.values().collect();
        let mut depth = 0;
        while depth < 32 {
            let tail = &line[cursor..];
            let mut matched = None;
            for node in nodes.iter().copied().filter(|n| self.visible(n, context)) {
                if let Ok((size, _)) = match_node(node, tail, context)
                    && size < tail.len()
                    && tail[size..].starts_with(char::is_whitespace)
                {
                    matched = Some((node, size));
                    if node.argument.is_none() {
                        break;
                    }
                }
            }
            let Some((node, size)) = matched else {
                break;
            };
            cursor += size;
            cursor = line.len() - line[cursor..].trim_start().len();
            nodes = self.children(node, context).iter().collect();
            depth += 1;
        }
        let tail = &line[cursor..];
        let prefix = tail.trim_start_matches(['"', '\'']);
        let mut values = BTreeSet::new();
        for node in nodes.into_iter().filter(|n| self.visible(n, context)) {
            for text in candidates(node, context) {
                if matches(text, prefix) {
                    let escaped = if text.contains(char::is_whitespace) || tail.starts_with('"') {
                        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
                    } else {
                        text.to_string()
                    };
                    values.insert(escaped);
                }
            }
        }
        Suggestions {
            start: line[..cursor].encode_utf16().count(),
            length: tail.encode_utf16().count(),
            values: values.into_iter().take(256).collect(),
        }
    }
}
