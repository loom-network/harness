//! Command declarations, parsing and completion for proxy-owned commands.

mod arguments;
mod help;
mod parse;
mod suggest;
#[cfg(test)]
mod tests;
mod usage;
mod wire;

pub use arguments::{Argument, Value};
pub use help::{HelpEntry, Usage};
pub use parse::{Invocation, ParseError};
pub use suggest::Suggestions;
pub use wire::{complete, merge};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Node {
    pub name: String,
    pub description: Option<String>,
    pub argument: Option<Argument>,
    pub permission: Option<String>,
    pub executable: bool,
    pub children: Vec<Node>,
    pub redirect: Option<String>,
    pub fork: bool,
    pub suggest: bool,
}

impl Node {
    pub fn literal(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
    pub fn arg(name: &str, argument: Argument) -> Self {
        Self {
            argument: Some(argument),
            ..Self::literal(name)
        }
    }
    pub fn runs(mut self) -> Self {
        self.executable = true;
        self
    }
    pub fn then(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }
    pub fn requires(mut self, permission: &str) -> Self {
        self.permission = Some(permission.into());
        self
    }
    pub fn can_use(&self, context: &Context) -> bool {
        self.permission
            .as_ref()
            .is_none_or(|p| context.permissions.contains("*") || context.permissions.contains(p))
    }
    fn validate(&self, depth: usize) -> Result<()> {
        ensure!(
            depth <= 32
                && !self.name.is_empty()
                && self.name.len() <= 64
                && self
                    .name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-:.".contains(&c)),
            "Invalid command node"
        );
        ensure!(
            !(self.redirect.is_some() && !self.children.is_empty()),
            "A redirect cannot also have children"
        );
        ensure!(
            !self.fork || self.redirect.is_some(),
            "Fork needs a redirect"
        );
        ensure!(
            self.description
                .as_ref()
                .is_none_or(|s| s.len() <= 256 && !s.chars().any(char::is_control)),
            "Invalid command description"
        );
        if let Some(argument) = &self.argument {
            argument.validate()?;
            ensure!(
                !matches!(argument, Argument::Greedy) || self.children.is_empty(),
                "Greedy arguments must be last"
            );
        }
        let mut children = BTreeSet::new();
        for child in &self.children {
            ensure!(children.insert(&child.name), "Duplicate child");
            child.validate(depth + 1)?;
        }
        Ok(())
    }
}

#[derive(Default, Clone)]
pub struct Context {
    pub suggestions: BTreeMap<String, Vec<String>>,
    pub tooltips: BTreeMap<String, harness_ui::Text>,
    pub permissions: BTreeSet<String>,
    pub players: BTreeMap<String, Uuid>,
    pub servers: BTreeSet<String>,
    pub modes: BTreeSet<String>,
    pub self_id: Option<Uuid>,
}

#[derive(Default, Clone)]
pub struct Dispatcher {
    pub roots: BTreeMap<String, Node>,
}

impl Dispatcher {
    pub fn register(&mut self, node: Node) -> Result<()> {
        ensure!(node.argument.is_none(), "Root commands must be literals");
        node.validate(0)?;
        ensure!(!self.roots.contains_key(&node.name), "Duplicate command");
        self.roots.insert(node.name.clone(), node);
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        fn check(node: &Node, tree: &Dispatcher) -> Result<()> {
            if let Some(target) = &node.redirect {
                ensure!(tree.roots.contains_key(target), "Unknown redirect");
            }
            for child in &node.children {
                check(child, tree)?;
            }
            Ok(())
        }
        for node in self.roots.values() {
            check(node, self)?;
        }
        for node in self.roots.values() {
            let mut visited = BTreeSet::new();
            let mut current = node;
            while let Some(target) = &current.redirect {
                ensure!(visited.insert(target), "Circular redirect");
                current = &self.roots[target];
            }
        }
        Ok(())
    }

    pub fn owns(&self, line: &str) -> bool {
        line.trim_start_matches('/')
            .split_whitespace()
            .next()
            .is_some_and(|name| self.roots.contains_key(name))
    }

    fn visible(&self, node: &Node, context: &Context) -> bool {
        if !node.can_use(context) {
            return false;
        }
        if let Some(name) = &node.redirect {
            let mut target = self.roots.get(name);
            while let Some(root) = target {
                if !root.can_use(context) {
                    return false;
                }
                let Some(next) = &root.redirect else {
                    return true;
                };
                target = self.roots.get(next);
            }
            return false;
        }
        node.executable
            || node
                .children
                .iter()
                .any(|child| self.visible(child, context))
    }

    fn children<'a>(&'a self, node: &'a Node, context: &Context) -> &'a [Node] {
        match &node.redirect {
            Some(name) => self
                .roots
                .get(name)
                .filter(|n| n.can_use(context))
                .map_or(&[], |n| self.children(n, context)),
            None => &node.children,
        }
    }
}
