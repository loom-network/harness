const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { backend, client, releases, schema, version } = require("./protocol-data.cjs");
const { matching, registries } = require("./registry-rules.cjs");
const { blockStates } = require("./block-state-rules.cjs");

function ranges(pairs) {
  const sorted = pairs.toSorted(([a], [b]) => a - b);
  const spans = [];
  for (const [source, target] of sorted) {
    assert.ok(source >= 0 && source <= 65535 && target >= 0 && target <= 65535);
    const current = spans.at(-1);
    assert.ok(!current || source > current[1], "Duplicate registry ID");
    if (current && source === current[1] + 1 && target === current[2] + source - current[0]) {
      current[1] = source;
    } else {
      spans.push([source, source, target]);
    }
  }
  return spans;
}

function generate(name, pairs) {
  const lines = ranges(pairs).map(([first, last, target]) => `    (${first}, ${last}, ${target}),`);
  return `#[rustfmt::skip]\npub(super) const ${name}: &[Range] = &[\n${lines.join("\n")}\n];\n`;
}

const output = path.resolve(__dirname, "../../crates/protocol/src/translation/registries");
const header = `// Generated from minecraft-data ${version}. Do not edit by hand.\n` +
  `// Regenerate with node tools/protocol/generate-registry-tables.cjs.\n\nuse super::Range;\n\n`;

function edge(source, target, prefix = "", layout = registries, aliases = {}) {
  for (const [direction, from, to] of [
    ["clientbound", source, target],
    ["serverbound", target, source],
  ]) {
    const effectNames = { BadLuck: "Unluck" };
    const key = name => entry => (name === "EFFECTS" ? effectNames : aliases[name])?.[entry.name] ?? entry.name;
    const constants = Object.entries(layout).map(([name, registry]) => {
      const pairs = matching(from[registry], to[registry], key(name));
      return generate(name, pairs.map(([a, b]) => [a.id, b.id]));
    });
    if (layout.BLOCKS) constants.push(generate("BLOCK_STATES", blockStates(from, to, key("BLOCKS"))));
    fs.writeFileSync(path.join(output, prefix + direction + ".rs"), header + constants.join("\n"));
  }
}

edge(backend, client);

const next = schema(releases.find(release => release.protocol === 772));
assert.deepEqual(next.protocol, client.protocol, "Protocol 772 needs packet layout conversions");
for (const key of ["BLOCKS", "ENTITIES", "EFFECTS", "PARTICLES"]) {
  const namesAndIds = data => data[registries[key]].map(({ name, id }) =>
    [key === "EFFECTS" && name === "BadLuck" ? "Unluck" : name, id]);
  assert.deepEqual(namesAndIds(client), namesAndIds(next), `${key} needs ID remapping`);
}
assert.deepEqual(ranges(blockStates(client, next)), [[0, client.blocksArray.at(-1).maxStateId, 0]]);
edge(client, next, "java1218_", { ITEMS: registries.ITEMS, SOUNDS: registries.SOUNDS });

const java1219 = schema(releases.find(release => release.protocol === 773));
const chain = { chain: "iron_chain" };
edge(next, java1219, "java1219_", registries, { ITEMS: chain, BLOCKS: chain });
const java12111 = schema(releases.find(release => release.protocol === 774));
edge(java1219, java12111, "java12111_");
