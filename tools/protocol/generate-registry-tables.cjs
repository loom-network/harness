const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { backend, client, version } = require("./protocol-data.cjs");

const registries = {
  BLOCKS: "blocksArray",
  ITEMS: "itemsArray",
  ENTITIES: "entitiesArray",
  EFFECTS: "effectsArray",
  PARTICLES: "particlesArray",
  SOUNDS: "soundsArray",
};

function matching(source, target) {
  const byName = new Map(target.map(entry => [entry.name, entry]));
  assert.equal(byName.size, target.length);
  return source.flatMap(entry => {
    const match = byName.get(entry.name);
    return match ? [[entry, match]] : [];
  });
}

function blockStates(source, target) {
  return matching(source.blocksArray, target.blocksArray).flatMap(([from, to]) => {
    const count = from.maxStateId - from.minStateId + 1;
    assert.deepEqual(from.states, to.states, `State layout changed for ${from.name}`);
    assert.equal(count, to.maxStateId - to.minStateId + 1);
    return Array.from({ length: count }, (_, offset) =>
      [from.minStateId + offset, to.minStateId + offset]);
  });
}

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
for (const [direction, source, target] of [
  ["clientbound", backend, client],
  ["serverbound", client, backend],
]) {
  const constants = Object.entries(registries).map(([name, registry]) =>
    generate(name, matching(source[registry], target[registry]).map(([from, to]) => [from.id, to.id])));
  constants.push(generate("BLOCK_STATES", blockStates(source, target)));
  const header = `// Generated from minecraft-data ${version}. Do not edit by hand.\n` +
    `// Regenerate with node tools/protocol/generate-registry-tables.cjs.\n\nuse super::Range;\n\n`;
  fs.writeFileSync(path.join(output, direction + ".rs"), header + constants.join("\n"));
}
