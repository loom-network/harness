const fs = require("node:fs");
const path = require("node:path");
const { backend, client, releases, schema, version } = require("./protocol-data.cjs");
const { packetRules } = require("./packet-rules.cjs");

function generate(name, phase, direction, origin, destination) {
  const rows = packetRules(phase, direction, origin, destination).map(({ name, target, encoding }) => {
    const mode = target === undefined ? encoding : `${encoding}(${target})`;
    return `    Packet { name: "${name}", encoding: Encoding::${mode} },`;
  });
  return `#[rustfmt::skip]\npub(super) const ${name}: &[Packet] = &[\n${rows.join("\n")}\n];\n`;
}

const output = path.resolve(__dirname, "../../crates/protocol/src/translation");

function edge(directory, source, target) {
  fs.mkdirSync(directory, { recursive: true });
  for (const phase of ["login", "configuration", "play"]) {
    const content = `// Generated from minecraft-data ${version}. Do not edit by hand.\n` +
      `// Regenerate with node tools/protocol/generate-packet-tables.cjs.\n\n` +
      `use super::{Encoding, Packet};\n\n` +
      generate("CLIENTBOUND", phase, "toClient", source, target) + "\n" +
      generate("SERVERBOUND", phase, "toServer", target, source);
    fs.writeFileSync(path.join(directory, phase + ".rs"), content);
  }
}

edge(output, backend, client);
const java1215 = schema(releases.find(release => release.protocol === 770));
edge(path.join(output, "java1215"), client, java1215);
const java1214 = schema(releases.find(release => release.protocol === 769));
edge(path.join(output, "java1214"), java1215, java1214);
const java1213 = schema(releases.find(release => release.protocol === 768));
edge(path.join(output, "java1213"), java1214, java1213);
const java1218 = schema(releases.find(release => release.protocol === 772));
const java1219 = schema(releases.find(release => release.protocol === 773));
edge(path.join(output, "java1219"), java1218, java1219);
const java12111 = schema(releases.find(release => release.protocol === 774));
edge(path.join(output, "java12111"), java1219, java12111);
const java261 = schema(releases.find(release => release.protocol === 775));
edge(path.join(output, "java261"), java12111, java261);
