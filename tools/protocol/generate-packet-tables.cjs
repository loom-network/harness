const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { backend, client, version } = require("./protocol-data.cjs");

function schemas(version, phase, direction) {
  const directionTypes = version.protocol[phase][direction].types;
  return {
    names: Object.entries(directionTypes.packet[1][0].type[1].mappings),
    packets: directionTypes.packet[1][1].type[1].fields,
    types: { ...version.protocol.types, ...directionTypes },
  };
}

function references(value, previous, next, checked) {
  if (typeof value === "string") {
    return checked.has(value) || (!Object.hasOwn(previous, value) && !Object.hasOwn(next, value)) ||
      compatible(value, previous, next, checked);
  }
  if (value && typeof value === "object") {
    return Object.values(value).every(entry => references(entry, previous, next, checked));
  }
  return true;
}

function compatible(name, previous, next, checked = new Set()) {
  if (!Object.hasOwn(previous, name) || JSON.stringify(previous[name]) !== JSON.stringify(next[name])) {
    return false;
  }
  checked.add(name);
  return references(previous[name], previous, next, checked);
}

function generate(name, phase, direction, origin, destination) {
  const before = schemas(origin, phase, direction);
  const after = schemas(destination, phase, direction);
  const target = new Map(after.names.map(([id, packet]) => [packet, id]));
  const rows = before.names.map(([id, packet], index) => {
    assert.equal(Number(id), index, `Non-contiguous ${phase} ${direction} packet IDs`);
    const to = target.get(packet);
    let mode = "Unmapped";
    if (to !== undefined) {
      const sameType = before.packets[packet] === after.packets[packet];
      const sameEncoding = sameType && compatible(before.packets[packet], before.types, after.types);
      mode = sameEncoding ? `Same(${to})` : `Rewrite(${to})`;
    }
    return `    Packet { name: "${packet}", encoding: Encoding::${mode} },`;
  });
  return `#[rustfmt::skip]\npub(super) const ${name}: &[Packet] = &[\n${rows.join("\n")}\n];\n`;
}

const output = path.resolve(__dirname, "../../crates/protocol/src/translation");
for (const phase of ["login", "configuration", "play"]) {
  const content = `// Generated from minecraft-data ${version}. Do not edit by hand.\n` +
    `// Regenerate with node tools/protocol/generate-packet-tables.cjs.\n\n` +
    `use super::{Encoding, Packet};\n\n` +
    generate("CLIENTBOUND", phase, "toClient", backend, client) + "\n" +
    generate("SERVERBOUND", phase, "toServer", client, backend);
  fs.writeFileSync(path.join(output, phase + ".rs"), content);
}
