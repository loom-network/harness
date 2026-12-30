const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { ranges, rustRanges } = require("./registry-rules.cjs");
const { readViaMappings } = require("./via-registries.cjs");

const registries = {
  BLOCKS: "blocks",
  BLOCK_STATES: "blockstates",
  ENTITIES: "entities",
  EFFECTS: "mob_effects",
  ITEMS: "items",
  PARTICLES: "particles",
  SOUNDS: "sounds",
  ATTRIBUTES: "attributes",
  BLOCK_ENTITIES: "blockentities",
  ITEM_COMPONENTS: "data_component_type",
  COMMAND_ARGUMENTS: "argumenttypes",
};
const clientboundOnly = new Set(["ATTRIBUTES", "BLOCK_ENTITIES", "ITEM_COMPONENTS", "COMMAND_ARGUMENTS"]);

function forward(mapping, offset) {
  return mapping.ids.flatMap((target, source) => {
    if (target === -1) return [];
    assert.ok(target >= 0 && target < mapping.mappedSize, `ID ${target} exceeds the destination registry`);
    return [[source + offset, target + offset]];
  });
}

function backward(pairs) {
  const candidates = new Map();
  const ambiguous = new Set();
  for (const [source, target] of pairs) {
    if (candidates.has(target)) ambiguous.add(target);
    candidates.set(target, source);
  }
  return [...candidates].filter(([target]) => !ambiguous.has(target));
}

const join = `const fn join<const LENGTH: usize>(parts: &[&[Range]]) -> [Range; LENGTH] {
    let mut output = [(0, 0, 0); LENGTH];
    let mut offset = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut index = 0;
        while index < parts[part].len() {
            output[offset] = parts[part][index];
            offset += 1;
            index += 1;
        }
        part += 1;
    }
    assert!(offset == LENGTH);
    output
}`;

async function writeTables(directory, header, tables, map) {
  await fs.mkdir(directory, { recursive: true });
  const modules = [];
  const exports = [];
  let split = false;
  for (const [name, pairs] of tables) {
    const spans = ranges(map(pairs));
    const fragments = [];
    for (let offset = 0; offset < spans.length; offset += 200) {
      const module = `${name.toLowerCase()}_${fragments.length}`;
      const body = rustRanges("RANGES", spans.slice(offset, offset + 200));
      await fs.writeFile(path.join(directory, `${module}.rs`), header + body);
      modules.push(`mod ${module};`);
      fragments.push(`${module}::RANGES`);
    }
    const array = fragments.length === 1 ? fragments[0] : `&join::<${spans.length}>(&[${fragments.join(", ")}])`;
    split ||= fragments.length !== 1;
    exports.push(`pub(super) const ${name}: &[Range] = ${array};`);
  }
  await fs.writeFile(path.join(directory, "mod.rs"),
    header + modules.join("\n") + "\n\n" + exports.join("\n") + "\n" + (split ? `\n${join}\n` : ""));
}

async function generate(input, from, to, output) {
  const mappings = await readViaMappings(input, from, to);
  const tables = Object.entries(registries).flatMap(([constant, registry]) => {
    if (!mappings[registry]) return [];
    const pairs = forward(mappings[registry], registry === "sounds" ? 1 : 0);
    return [[constant, pairs]];
  });
  const prefix = `java${to.replaceAll(".", "")}_`;
  const header = `// Generated from ViaVersion 5.13.2 mappings ${from} to ${to}.\n` +
    "// Regenerate with node tools/protocol/generate-via-registry-tables.cjs.\n\nuse super::Range;\n\n";
  await writeTables(path.join(output, prefix + "clientbound"), header, tables, pairs => pairs);
  const inverseTables = tables.filter(([name]) => !clientboundOnly.has(name));
  await writeTables(path.join(output, prefix + "serverbound"), header, inverseTables, backward);
}

const [input, from, to] = process.argv.slice(2);
assert.ok(input && /^\d+\.\d+$/.test(from) && /^\d+\.\d+$/.test(to),
  "Usage: generate-via-registry-tables.cjs DATA_DIRECTORY FROM_RELEASE TO_RELEASE");
const output = path.resolve(__dirname, "../../crates/protocol/src/translation/registries");
generate(input, from, to, output).catch(error => { console.error(error.message); process.exitCode = 1; });
