const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { releases, schema } = require("./protocol-data.cjs");

function integer(value) {
  const bytes = [];
  while (value > 127) {
    bytes.push((value & 127) | 128);
    value >>>= 7;
  }
  bytes.push(value);
  return Buffer.from(bytes);
}

function string(value) {
  const bytes = Buffer.from(value, "utf8");
  return Buffer.concat([integer(bytes.length), bytes]);
}

function entry({ key, value }) {
  const named = nbt.writeUncompressed({ ...value, name: "" }, "big");
  assert.deepEqual([...named.subarray(0, 3)], [10, 0, 0]);
  return Buffer.concat([string(key), Buffer.from([1, 10]), named.subarray(3)]);
}

const java12111 = schema(releases.find(release => release.protocol === 774));
const codecs = java12111.loginPacket.dimensionCodec;
const directory = path.resolve(__dirname, "../../crates/protocol/registries/774");
fs.mkdirSync(directory, { recursive: true });
for (const name of ["timeline", "zombie_nautilus_variant", "test_environment", "test_instance"]) {
  const registry = codecs[`minecraft:${name}`];
  const packet = Buffer.concat([Buffer.from([7]), string(registry.id),
    integer(registry.entries.length), ...registry.entries.map(entry)]);
  fs.writeFileSync(path.join(directory, `${name}.bin`), packet);
}
