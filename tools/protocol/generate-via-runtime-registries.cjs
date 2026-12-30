const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");

function integer(value) {
  const bytes = [];
  while (value >= 128) {
    bytes.push((value & 127) | 128);
    value >>>= 7;
  }
  bytes.push(value);
  return Buffer.from(bytes);
}

function string(value) {
  const utf8 = Buffer.from(value, "utf8");
  return Buffer.concat([integer(utf8.length), utf8]);
}

function entry(key, value) {
  const named = nbt.writeUncompressed({ ...value, name: "" }, "big");
  assert.deepEqual([...named.subarray(1, 3)], [0, 0]);
  const namespaced = key.includes(":") ? key : `minecraft:${key}`;
  return Buffer.concat([string(namespaced), Buffer.from([1, named[0]]), named.subarray(3)]);
}

async function generate(directory, output, registry) {
  const source = path.join(directory, `${registry.replaceAll("_", "-")}-registry-26.4.nbt`);
  const { parsed } = await nbt.parse(await fs.readFile(source));
  assert.equal(parsed.type, "compound", `Invalid ${registry} registry`);
  const entries = Object.entries(parsed.value).map(([key, value]) => entry(key, value));
  const packet = Buffer.concat([Buffer.from([7]), string(`minecraft:${registry}`),
    integer(entries.length), ...entries]);
  await fs.writeFile(path.join(output, `${registry}.bin`), packet);
}

async function run(directory) {
  const output = path.resolve(__dirname, "../../crates/protocol/registries/778");
  await fs.mkdir(output, { recursive: true });
  await Promise.all(["block_sound_set", "dispense_behavior"].map(registry => generate(directory, output, registry)));
}

const [directory] = process.argv.slice(2);
assert.ok(directory, "Usage: generate-via-runtime-registries.cjs DATA_DIRECTORY");
run(directory).catch(error => { console.error(error.message); process.exitCode = 1; });
