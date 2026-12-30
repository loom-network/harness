const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { backend, client, releases, schema, version } = require("./protocol-data.cjs");
const { matching, ranges, registries, rustTable } = require("./registry-rules.cjs");
const { blockStates } = require("./block-state-rules.cjs");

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
      return rustTable(name, pairs.map(([a, b]) => [a.id, b.id]));
    });
    if (layout.BLOCKS) constants.push(rustTable("BLOCK_STATES", blockStates(from, to, key("BLOCKS"))));
    if (source.version.version === 767 && target.version.version < 770 && direction === "clientbound") {
      const entries = schema => Object.entries(schema.protocol.types.SlotComponentType[1].mappings)
        .map(([id, name]) => ({id: Number(id), name}));
      const component = name => name === "fire_resistant" ? "damage_resistant" : name;
      const pairs = matching(entries(from), entries(to), entry => component(entry.name));
      constants.push(rustTable("LEGACY_COMPONENTS", pairs.map(([a, b]) => [a.id, b.id])));
    }
    fs.writeFileSync(path.join(output, prefix + direction + ".rs"), header + constants.join("\n"));
  }
}

edge(backend, client);

for (const [protocol, prefix] of [[768, "java1213_"], [769, "java1214_"]]) {
  const target = schema(releases.find(release => release.protocol === protocol));
  edge(backend, target, prefix, registries, {
    ENTITIES: { boat: "oak_boat", chest_boat: "oak_chest_boat" },
  });
}

const java1215 = schema(releases.find(release => release.protocol === 770));
edge(backend, java1215, "java1215_", registries, {
  ENTITIES: { boat: "oak_boat", chest_boat: "oak_chest_boat", potion: "splash_potion" },
});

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
const java261 = schema(releases.find(release => release.protocol === 775));
edge(java12111, java261, "java261_");
