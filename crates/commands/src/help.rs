use crate::{
    Context, Dispatcher, Node,
    wire::{self, WireNode},
};
use anyhow::Result;
use std::collections::BTreeMap;

pub struct HelpEntry {
    pub name: String,
    pub description: Option<String>,
    pub usages: Vec<Usage>,
}

pub struct Usage {
    pub syntax: String,
    pub suggestion: String,
    pub description: Option<String>,
}

impl HelpEntry {
    fn new(name: &str, description: Option<String>) -> Self {
        Self {
            name: name.into(),
            description,
            usages: Vec::new(),
        }
    }

    fn add(&mut self, syntax: &str, description: Option<String>) {
        let prefix = syntax.split(" <").next().unwrap_or(syntax);
        let suggestion = if prefix == syntax {
            prefix.to_owned()
        } else {
            format!("{prefix} ")
        };
        self.usages.push(Usage {
            syntax: syntax.into(),
            suggestion,
            description,
        });
    }
}

fn extend(parent: &str, name: &str, argument: bool) -> String {
    if argument {
        format!("{parent} <{name}>")
    } else {
        format!("{parent} {name}")
    }
}

impl Dispatcher {
    pub fn help(&self, backend: Option<&[u8]>, context: &Context) -> Result<Vec<HelpEntry>> {
        let mut entries = BTreeMap::new();
        if let Some(data) = backend {
            let (nodes, root) = wire::decode(data)?;
            let mut budget = 32768;
            for &index in &nodes[root].children {
                let node = &nodes[index];
                if node.flags & 3 != 1
                    || self.roots.contains_key(&node.name)
                    || !node
                        .name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_-:.".contains(&c))
                    || node.name.is_empty()
                    || node.name.len() > 128
                {
                    continue;
                }
                let mut entry = HelpEntry::new(&node.name, None);
                backend_usage(
                    &nodes,
                    index,
                    &format!("/{}", node.name),
                    &mut entry,
                    0,
                    &mut budget,
                );
                if !entry.usages.is_empty() {
                    entries.insert(entry.name.clone(), entry);
                }
            }
        }
        for node in self.roots.values().filter(|n| self.visible(n, context)) {
            let mut entry = HelpEntry::new(&node.name, node.description.clone());
            self.usage_paths(node, context, &format!("/{}", node.name), &mut entry, 0);
            if !entry.usages.is_empty() {
                entries.insert(entry.name.clone(), entry);
            }
        }
        Ok(entries.into_values().collect())
    }

    fn usage_paths(
        &self,
        node: &Node,
        context: &Context,
        syntax: &str,
        entry: &mut HelpEntry,
        depth: usize,
    ) {
        if depth > 32 || entry.usages.len() >= 128 {
            return;
        }
        let mut target = node;
        while let Some(name) = &target.redirect {
            target = &self.roots[name];
            if !target.can_use(context) {
                return;
            }
        }
        if target.executable {
            entry.add(
                syntax,
                node.description
                    .clone()
                    .or_else(|| target.description.clone()),
            );
        }
        for child in target.children.iter().filter(|n| self.visible(n, context)) {
            let path = extend(syntax, &child.name, child.argument.is_some());
            self.usage_paths(child, context, &path, entry, depth + 1);
        }
    }
}

fn backend_usage(
    nodes: &[WireNode],
    index: usize,
    syntax: &str,
    entry: &mut HelpEntry,
    depth: usize,
    budget: &mut usize,
) {
    if depth > 24 || entry.usages.len() >= 128 || *budget == 0 || syntax.len() > 256 {
        return;
    }
    *budget -= 1;
    let node = &nodes[index];
    let target = node.redirect.map_or(node, |i| &nodes[i]);
    if node.flags & 4 != 0
        || target.flags & 4 != 0
        || node.redirect.is_some() && target.flags & 3 == 0
    {
        entry.add(syntax, None);
    }
    if target.flags & 3 == 0 {
        return;
    }
    for &child in &target.children {
        let next = &nodes[child];
        if next.name.len() > 64 || next.name.chars().any(char::is_control) {
            continue;
        }
        let path = extend(syntax, &next.name, next.flags & 3 == 2);
        backend_usage(nodes, child, &path, entry, depth + 1, budget);
    }
}

#[test]
fn help_uses_visible_paths_and_respects_shadows() {
    let mut tree = Dispatcher::default();
    tree.register(Node::literal("hub").runs()).unwrap();
    tree.register(
        Node::literal("test")
            .then(Node::literal("read").runs())
            .then(Node::literal("write").requires("admin").runs()),
    )
    .unwrap();
    let mut data = vec![0x11, 3, 0, 2, 1, 2, 5, 0];
    harness_protocol::packet::string("hub", &mut data);
    data.extend([5, 0]);
    harness_protocol::packet::string("say", &mut data);
    data.push(0);
    let entries = tree.help(Some(&data), &Context::default()).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].usages.len(), 1);
    assert_eq!(entries[2].usages[0].syntax, "/test read");
}
