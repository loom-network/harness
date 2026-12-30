const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");

// ViaVersion publishes each packet ID as the ordinal of its enum constant.
async function names(directory, type) {
  const java = await fs.readFile(path.join(directory, `${type}.java`), "utf8");
  assert.match(java, /getId\(\)\s*\{\s*return ordinal\(\);/, `Expected ordinal IDs in ${type}`);
  const entries = [...java.matchAll(/^    ([A-Z][A-Z0-9_]+)[,;]/gm)];
  assert.ok(entries.length > 0, `Missing packet enums in ${type}`);
  return entries.map(([, name]) => name);
}

function remap(source, target, aliases = {}) {
  const ids = new Map(target.map((name, id) => [name, id]));
  return source.map(name => ids.get(aliases[name] ?? name) ?? -1);
}

function array(name, ids) {
  const lines = [];
  for (let index = 0; index < ids.length; index += 12) {
    lines.push(`    ${ids.slice(index, index + 12).join(", ")},`);
  }
  return `#[rustfmt::skip]\npub(super) const ${name}: &[i16] = &[\n${lines.join("\n")}\n];\n`;
}

const packetTypes = {
  "26.3": {
    CLIENTBOUND_PLAY: ["ClientboundPackets26_1", "ClientboundPackets26_3"],
    CLIENTBOUND_CONFIGURATION: ["ClientboundConfigurationPackets1_21_9", "ClientboundConfigurationPackets26_3"],
    SERVERBOUND_PLAY: ["ServerboundPackets26_3", "ServerboundPackets26_1", {
      PUNCH: "SWING", SPECTATOR_ACTION: "SPECTATE_ENTITY",
    }],
  },
  "26.4": {
    CLIENTBOUND_PLAY: ["ClientboundPackets26_3", "ClientboundPackets26_4"],
    CLIENTBOUND_CONFIGURATION: ["ClientboundConfigurationPackets26_3", "ClientboundConfigurationPackets26_4"],
  },
};

async function generate(directory, version, output) {
  const tables = await Promise.all(Object.entries(packetTypes[version]).map(async ([name, [from, to, aliases]]) => {
    const [source, target] = await Promise.all([names(directory, from), names(directory, to)]);
    const ids = remap(source, target, aliases);
    assert.ok(ids.every(id => id >= 0), `Missing ${name} packet equivalent`);
    return array(name, ids);
  }));
  await fs.mkdir(path.dirname(output), { recursive: true });
  await fs.writeFile(output,
    "// Generated from ViaVersion 5.13.2 packet ordinals.\n" +
    "// Regenerate with node tools/protocol/generate-ordinal-edge.cjs.\n\n" + tables.join("\n"));
}

const [directory, version, output] = process.argv.slice(2);
assert.ok(directory && Object.hasOwn(packetTypes, version) && output,
  "Usage: generate-ordinal-edge.cjs INPUT_DIRECTORY RELEASE OUTPUT_FILE");
generate(directory, version, output).catch(error => { console.error(error.message); process.exitCode = 1; });
