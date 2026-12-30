const fs = require("node:fs");
const path = require("node:path");
const { backend, client, version } = require("./protocol-data.cjs");
const { packetRules } = require("./packet-rules.cjs");

function generate(name, phase, direction, origin, destination) {
  const rows = packetRules(phase, direction, origin, destination).map(({ name, target, encoding }) => {
    const mode = target === undefined ? encoding : `${encoding}(${target})`;
    return `    Packet { name: "${name}", encoding: Encoding::${mode} },`;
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
