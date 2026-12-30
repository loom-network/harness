use super::{Target, java264::arguments};
use crate::command_tree::read_argument_payload;
use crate::packet::{Fields, varint};
use anyhow::{Context, Result, bail, ensure};

pub(super) fn rewrite(payload: &[u8], target: Target) -> Result<Vec<u8>> {
    let mut fields = Fields::new(payload);
    let nodes = fields.int()?;
    ensure!((1..=16384).contains(&nodes), "Invalid command tree size");
    let mut output = Vec::with_capacity(payload.len());
    varint(nodes, &mut output);
    for _ in 0..nodes {
        let header = fields.rest();
        let flags = fields.byte()?;
        let kind = flags & 3;
        ensure!(kind <= 2, "Unsupported node type");
        let child_count = fields.int()?;
        ensure!(child_count <= nodes, "Invalid command child count");
        for _ in 0..child_count {
            ensure!(fields.int()? < nodes, "Invalid command child");
        }
        if flags & 8 != 0 {
            ensure!(fields.int()? < nodes, "Invalid command redirect");
        }
        if kind != 0 {
            fields.string(32767)?;
        }
        output.extend_from_slice(&header[..header.len() - fields.rest().len()]);
        if kind == 2 {
            let original = fields.int()?;
            let parser = match original {
                0..=16 => original,
                17..=46 => original + 1,
                47..=52 => original + 2,
                53 => 56,
                _ => bail!("Unknown 1.21.1 argument parser {original}"),
            };
            let parser = target
                .modern_argument(parser)
                .context("Unknown command argument parser")?;
            if target >= Target::Java264 {
                arguments::rewrite(original, parser, &mut fields, &mut output)?;
                if flags & 16 != 0 {
                    varint(arguments::suggestion(fields.string(32767)?), &mut output);
                }
            } else {
                varint(parser, &mut output);
                let argument = fields.rest();
                read_argument_payload(&mut fields, original)?;
                if flags & 16 != 0 {
                    fields.string(32767)?;
                }
                output.extend_from_slice(&argument[..argument.len() - fields.rest().len()]);
            }
        }
    }
    let root = fields.int()?;
    ensure!(root < nodes, "Invalid command root");
    fields.finish()?;
    varint(root, &mut output);
    Ok(output)
}
