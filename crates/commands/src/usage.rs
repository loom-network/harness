use super::{Context, Dispatcher, Node, parse::match_node};

impl Dispatcher {
    pub fn usage(&self, line: &str, context: &Context) -> String {
        let mut rest = line.trim_start_matches('/').trim();
        let mut nodes: Vec<&Node> = self.roots.values().collect();
        while !rest.is_empty() {
            let Some((node, used)) = nodes.iter().find_map(|node| {
                let (size, _) = match_node(node, rest, context).ok()?;
                (size > 0 && (size == rest.len() || rest[size..].starts_with(char::is_whitespace)))
                    .then_some((*node, size))
            }) else {
                break;
            };
            rest = rest[used..].trim_start();
            nodes = self.children(node, context).iter().collect();
        }
        let mut usage = format!("/{}", line.trim().trim_start_matches('/'));
        for _ in 0..16 {
            let allowed = nodes
                .into_iter()
                .filter(|n| self.visible(n, context))
                .collect::<Vec<_>>();
            let Some(first) = allowed.first() else {
                break;
            };
            usage.push(' ');
            if allowed.len() > 1 {
                usage.push_str(
                    &allowed
                        .iter()
                        .map(|node| node.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" | "),
                );
                break;
            }
            if first.argument.is_some() {
                usage.push_str(&format!("<{}>", first.name));
            } else {
                usage.push_str(&first.name);
            }
            if first.executable {
                break;
            }
            nodes = self.children(first, context).iter().collect();
        }
        usage
    }
}
