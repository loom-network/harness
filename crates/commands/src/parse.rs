use crate::{Argument, Context, Dispatcher, Node, Value};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Invocation {
    pub command: String,
    pub literals: Vec<String>,
    pub path: Vec<String>,
    pub arguments: BTreeMap<String, Value>,
    pub fork: bool,
    pub fork_argument: Option<String>,
}

impl Invocation {
    /// Expand a player-list redirect into one invocation per distinct target.
    pub fn branches(&self) -> Vec<Self> {
        let Some(name) = &self.fork_argument else {
            return vec![self.clone()];
        };
        let Some(Value::Players(players)) = self.arguments.get(name) else {
            return vec![self.clone()];
        };
        let mut seen = std::collections::BTreeSet::new();
        players
            .iter()
            .filter(|id| seen.insert(**id))
            .map(|id| {
                let mut branch = self.clone();
                branch.arguments.insert(name.clone(), Value::Player(*id));
                branch.fork_argument = None;
                branch
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub cursor: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}", self.message, self.cursor)
    }
}

pub(crate) fn token(text: &str, argument: &Argument) -> Result<(String, usize), &'static str> {
    if matches!(argument, Argument::Greedy) {
        return Ok((text.to_owned(), text.len()));
    }
    let Some(quote) = text.chars().next().filter(|c| matches!(c, '\'' | '"')) else {
        let length = text.find(char::is_whitespace).unwrap_or(text.len());
        return Ok((text[..length].to_string(), length));
    };
    if !matches!(argument, Argument::String | Argument::Choice { .. }) {
        return Err("Expected unquoted argument");
    }
    let mut value = String::new();
    let mut escape = false;
    for (index, c) in text.char_indices().skip(1) {
        if escape {
            if c != quote && c != '\\' {
                return Err("Invalid escape");
            }
            value.push(c);
            escape = false;
        } else if c == '\\' {
            escape = true;
        } else if c == quote {
            return Ok((value, index + 1));
        } else {
            value.push(c);
        }
    }
    Err("Unclosed quote")
}

pub(crate) fn match_node(
    node: &Node,
    text: &str,
    context: &Context,
) -> Result<(usize, Option<Value>), &'static str> {
    if !node.can_use(context) {
        return Err("Permission denied");
    }
    if let Some(argument) = &node.argument {
        let (value, length) = token(text, argument)?;
        if length == 0 {
            return Err("Expected an argument");
        }
        let value = argument.parse(&value, context)?;
        if text[length..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace())
        {
            return Err("Expected a space");
        }
        return Ok((length, Some(value)));
    }
    let size = text.find(char::is_whitespace).unwrap_or(text.len());
    if text[..size] != node.name {
        return Err("Unknown literal");
    }
    Ok((size, None))
}

impl Dispatcher {
    pub fn parse(&self, line: &str, context: &Context) -> Result<Invocation, ParseError> {
        let start = usize::from(line.starts_with('/'));
        let text = &line[start..];
        let word = text.split_whitespace().next().unwrap_or_default();
        let root = self.roots.get(word).ok_or(ParseError {
            cursor: start,
            message: "Unknown command",
        })?;
        let invocation = Invocation {
            command: root.name.clone(),
            literals: Vec::new(),
            path: Vec::new(),
            arguments: BTreeMap::new(),
            fork: false,
            fork_argument: None,
        };
        let mut attempts = 512;
        self.visit(root, line, start, context, invocation, &mut attempts)
    }

    fn visit(
        &self,
        node: &Node,
        line: &str,
        cursor: usize,
        context: &Context,
        mut invocation: Invocation,
        attempts: &mut usize,
    ) -> Result<Invocation, ParseError> {
        if *attempts == 0 {
            return Err(ParseError {
                cursor,
                message: "Command too complex",
            });
        }
        *attempts -= 1;
        let (used, value) = match_node(node, &line[cursor..], context)
            .map_err(|message| ParseError { cursor, message })?;
        invocation.path.push(node.name.clone());
        if let Some(value) = value {
            invocation.arguments.insert(node.name.clone(), value);
        } else {
            invocation.literals.push(node.name.clone());
        }
        invocation.fork |= node.fork;
        if node.fork && matches!(node.argument, Some(Argument::Players)) {
            invocation.fork_argument = Some(node.name.clone());
        }
        if let Some(target) = &node.redirect {
            let permitted = self
                .roots
                .get(target)
                .is_some_and(|root| self.visible(root, context));
            if !permitted {
                return Err(ParseError {
                    cursor,
                    message: "Permission denied",
                });
            }
            let mut root = &self.roots[target];
            while let Some(name) = &root.redirect {
                root = &self.roots[name];
            }
            invocation.command = root.name.clone();
            invocation.path = vec![root.name.clone()];
        }
        let tail = &line[cursor + used..];
        let remaining = tail.trim_start();
        let next = line.len() - remaining.len();
        if remaining.is_empty() {
            if node.executable
                || node.redirect.is_some() && self.roots[&invocation.command].executable
            {
                return Ok(invocation);
            }
            return Err(ParseError {
                cursor: next,
                message: "Missing required argument",
            });
        }
        let candidates = self.children(node, context);
        let literal = remaining.split_whitespace().next().unwrap_or_default();
        let exact = candidates
            .iter()
            .any(|n| n.argument.is_none() && n.name == literal);
        let mut best = ParseError {
            cursor: next,
            message: "Unexpected argument",
        };
        for child in candidates {
            if exact && child.name != literal || !exact && child.argument.is_none() {
                continue;
            }
            match self.visit(child, line, next, context, invocation.clone(), attempts) {
                Ok(value) => return Ok(value),
                Err(error) if error.cursor >= best.cursor => best = error,
                Err(_) => {}
            }
        }
        Err(best)
    }
}
