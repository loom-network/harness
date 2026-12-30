use crate::command_tree::read_argument_payload;
use crate::packet::{Fields, varint};
use anyhow::{Result, bail};

const WORD: usize = 62;
const QUOTED_STRING: usize = 42;
const GREEDY_STRING: usize = 20;

pub(in crate::translation) fn rewrite(
    original: usize,
    parser: usize,
    fields: &mut Fields<'_>,
    output: &mut Vec<u8>,
) -> Result<()> {
    if original == 5 {
        let id = match fields.int()? {
            0 => WORD,
            1 => QUOTED_STRING,
            2 => GREEDY_STRING,
            mode => bail!("Unknown Brigadier string mode {mode}"),
        };
        varint(id, output);
        return Ok(());
    }
    varint(parser, output);
    match parser {
        58 | 60 | 61 => output.push(1),
        7 | 8 | 30 | 31 | 32 | 50 => varint(1, output),
        _ => {}
    }
    let argument = fields.rest();
    read_argument_payload(fields, original)?;
    output.extend_from_slice(&argument[..argument.len() - fields.rest().len()]);
    Ok(())
}

pub(in crate::translation) fn suggestion(name: &str) -> usize {
    match name.strip_prefix("minecraft:").unwrap_or(name) {
        "available_sounds" => 1,
        "summonable_entities" => 2,
        "post_effects" => 3,
        _ => 0,
    }
}

#[test]
fn preserves_greedy_string_and_minimum_time_arguments() -> Result<()> {
    let mut output = Vec::new();
    rewrite(5, QUOTED_STRING, &mut Fields::new(&[2]), &mut output)?;
    assert_eq!(output, [GREEDY_STRING as u8]);
    output.clear();
    rewrite(42, 58, &mut Fields::new(&[0, 0, 0, 20]), &mut output)?;
    assert_eq!(output, [58, 1, 0, 0, 0, 20]);
    Ok(())
}
