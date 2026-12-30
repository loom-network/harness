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

function generate(protocol, names, order = {}) {
  const data = schema(releases.find(release => release.protocol === protocol));
  const codecs = data.loginPacket.dimensionCodec;
  const directory = path.resolve(__dirname, "../../crates/protocol/registries", String(protocol));
  fs.mkdirSync(directory, { recursive: true });
  for (const name of names) {
    const registry = codecs[`minecraft:${name}`];
    const entries = order[name]?.map(key => {
      const value = registry.entries.find(entry => entry.key === `minecraft:${key}`);
      assert.ok(value, `Missing ${name} entry ${key}`);
      return value;
    }) ?? registry.entries;
    const packet = Buffer.concat([Buffer.from([7]), string(registry.id),
      integer(entries.length), ...entries.map(entry)]);
    fs.writeFileSync(path.join(directory, `${name}.bin`), packet);
  }
}

generate(774, ["timeline", "zombie_nautilus_variant", "test_environment", "test_instance"]);
generate(775, ["timeline", "world_clock", "pig_sound_variant", "cow_sound_variant",
  "chicken_sound_variant", "cat_sound_variant", "frog_variant", "cat_variant", "pig_variant",
  "cow_variant", "chicken_variant", "wolf_sound_variant", "trim_material"], {
  frog_variant: ["temperate", "warm", "cold"],
  cat_variant: ["tabby", "black", "red", "siamese", "british_shorthair", "calico", "persian",
    "ragdoll", "white", "jellie", "all_black"],
  pig_variant: ["temperate", "warm", "cold"],
  cow_variant: ["temperate", "warm", "cold"],
  chicken_variant: ["temperate", "warm", "cold"],
  wolf_sound_variant: ["classic"],
  trim_material: ["resin"],
});
