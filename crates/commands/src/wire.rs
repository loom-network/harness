use crate::{Argument, Context, Dispatcher, Node};
use anyhow::{Result, ensure};
use harness_protocol::packet::{Fields, string, varint};
use std::collections::HashSet;

pub(super) struct WireNode {
    pub flags: u8,
    pub children: Vec<usize>,
    pub name: String,
    pub redirect: Option<usize>,
    body: Vec<u8>,
}

impl WireNode {
    fn write(&self, bytes: &mut Vec<u8>) {
        bytes.push(self.flags);
        varint(self.children.len(), bytes);
        for id in &self.children {
            varint(*id, bytes);
        }
        bytes.extend_from_slice(&self.body);
    }

    fn read(data: &[u8], fields: &mut Fields<'_>, count: usize) -> Result<Self> {
        let flags = fields.byte()?;
        let length = fields.int()?;
        ensure!(length <= count, "Invalid child count");
        let mut children = Vec::with_capacity(length);
        for _ in 0..length {
            let index = fields.int()?;
            ensure!(index < count, "Invalid child");
            children.push(index);
        }
        let start = data.len() - fields.rest().len();
        let redirect = (flags & 8 != 0).then(|| fields.int()).transpose()?;
        ensure!(redirect.is_none_or(|id| id < count), "Invalid redirect");
        let name = match flags & 3 {
            0 => String::new(),
            1 | 2 => fields.string(32767)?.into(),
            _ => anyhow::bail!("Unsupported node type"),
        };
        if flags & 3 == 2 {
            let parser = fields.int()?;
            match parser {
                1..=4 => {
                    let bounds = fields.byte()?;
                    let width = if parser == 1 || parser == 3 { 4 } else { 8 };
                    fields.take(width * (bounds & 3).count_ones() as usize)?;
                }
                5 => {
                    fields.int()?;
                }
                6 | 30 => {
                    fields.byte()?;
                }
                42 => {
                    fields.take(4)?;
                }
                43..=46 => {
                    fields.string(32767)?;
                }
                0..=53 => {}
                _ => anyhow::bail!("Unknown argument parser"),
            }
            if flags & 16 != 0 {
                fields.string(32767)?;
            }
        }
        let end = data.len() - fields.rest().len();
        Ok(Self {
            flags,
            children,
            redirect,
            name,
            body: data[start..end].to_vec(),
        })
    }
}

fn bounds<T: Copy>(
    bytes: &mut Vec<u8>,
    kind: u8,
    min: Option<T>,
    max: Option<T>,
    encode: impl Fn(T, &mut Vec<u8>),
) {
    bytes.push(kind);
    bytes.push(u8::from(min.is_some()) | (u8::from(max.is_some()) << 1));
    for value in min.into_iter().chain(max) {
        encode(value, bytes);
    }
}

fn argument(bytes: &mut Vec<u8>, arg: &Argument) -> bool {
    match arg {
        Argument::Bool => bytes.push(0),
        Argument::Integer { min, max } => bounds(bytes, 3, *min, *max, |v, b| {
            b.extend_from_slice(&v.to_be_bytes())
        }),
        Argument::Long { min, max } => bounds(bytes, 4, *min, *max, |v, b| {
            b.extend_from_slice(&v.to_be_bytes())
        }),
        Argument::Float { min, max } => bounds(bytes, 1, *min, *max, |v, b| {
            b.extend_from_slice(&v.to_be_bytes())
        }),
        Argument::Double { min, max } => bounds(bytes, 2, *min, *max, |v, b| {
            b.extend_from_slice(&v.to_be_bytes())
        }),
        Argument::String => bytes.extend([5, 1]),
        Argument::Greedy => bytes.extend([5, 2]),
        Argument::Uuid => bytes.push(53),
        Argument::Word => bytes.extend([5, 0]),
        _ => {
            bytes.extend([5, 0]);
            string("minecraft:ask_server", bytes);
            return true;
        }
    }
    false
}

fn append(
    nodes: &mut Vec<WireNode>,
    node: &Node,
    context: &Context,
    tree: &Dispatcher,
    roots: &std::collections::BTreeMap<String, usize>,
    index: usize,
) {
    let mut flags = if node.argument.is_some() { 2 } else { 1 };
    if node.executable {
        flags |= 4;
    }
    let mut body = Vec::new();
    if let Some(redirect) = node.redirect.as_ref().and_then(|name| roots.get(name)) {
        flags |= 8;
        varint(*redirect, &mut body);
    }
    string(&node.name, &mut body);
    if let Some(arg) = &node.argument {
        if argument(&mut body, arg) {
            flags |= 16;
        } else if node.suggest {
            string("minecraft:ask_server", &mut body);
            flags |= 16;
        }
    }
    let mut children = Vec::new();
    for child in node.children.iter().filter(|n| tree.visible(n, context)) {
        let child_index = nodes.len();
        nodes.push(WireNode {
            flags: 0,
            redirect: None,
            children: Vec::new(),
            name: String::new(),
            body: Vec::new(),
        });
        append(nodes, child, context, tree, roots, child_index);
        children.push(child_index);
    }
    nodes[index] = WireNode {
        flags,
        children,
        redirect: node
            .redirect
            .as_ref()
            .and_then(|name| roots.get(name).copied()),
        body,
        name: node.name.clone(),
    };
}

pub fn merge(data: &[u8], tree: &Dispatcher, context: &Context) -> Result<Vec<u8>> {
    let (mut nodes, root) = decode(data)?;
    let count = nodes.len();
    let hidden: HashSet<_> = tree.roots.keys().collect();
    let mut children = nodes[root]
        .children
        .iter()
        .copied()
        .filter(|id| !hidden.contains(&nodes[*id].name))
        .collect::<Vec<_>>();
    let roots: std::collections::BTreeMap<_, _> = tree
        .roots
        .values()
        .filter(|n| tree.visible(n, context))
        .enumerate()
        .map(|(i, node)| (node.name.clone(), count + i))
        .collect();
    for _ in 0..roots.len() {
        nodes.push(WireNode {
            flags: 0,
            redirect: None,
            children: Vec::new(),
            name: String::new(),
            body: Vec::new(),
        });
    }
    for (name, index) in &roots {
        append(&mut nodes, &tree.roots[name], context, tree, &roots, *index);
        children.push(*index);
    }
    nodes[root].children = children;
    let mut output = vec![0x11];
    varint(nodes.len(), &mut output);
    for node in nodes {
        node.write(&mut output);
    }
    varint(root, &mut output);
    Ok(output)
}

pub(super) fn decode(data: &[u8]) -> Result<(Vec<WireNode>, usize)> {
    let mut fields = Fields::new(data);
    ensure!(fields.byte()? == 0x11, "Expected command tree");
    let count = fields.int()?;
    ensure!((1..=16384).contains(&count), "Invalid command tree size");
    let nodes = (0..count)
        .map(|_| WireNode::read(data, &mut fields, count))
        .collect::<Result<Vec<_>>>()?;
    let root = fields.int()?;
    fields.finish()?;
    ensure!(
        root < count && nodes[root].flags & 3 == 0,
        "Missing root node"
    );
    Ok((nodes, root))
}

pub fn complete(data: &[u8], tree: &Dispatcher, context: &Context) -> Result<Option<Vec<u8>>> {
    let mut fields = Fields::new(data);
    ensure!(fields.byte()? == 11, "Expected suggestion request");
    let transaction = fields.int()?;
    let line = fields.string(32767)?;
    fields.finish()?;
    if !tree.owns(line) {
        return Ok(None);
    }
    let result = tree.suggest(line, context);
    let mut bytes = vec![0x10];
    for n in [
        transaction,
        result.start,
        result.length,
        result.values.len(),
    ] {
        varint(n, &mut bytes);
    }
    for value in result.values {
        string(&value, &mut bytes);
        let mut tooltip = Vec::new();
        if let Some(text) = context.tooltips.get(&value)
            && harness_protocol::presentation::component(text, &mut tooltip).is_ok()
            && tooltip.len() <= 4096
        {
            bytes.push(1);
            bytes.extend(tooltip);
        } else {
            bytes.push(0);
        }
    }
    Ok(Some(bytes))
}
