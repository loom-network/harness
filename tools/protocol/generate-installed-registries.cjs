const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { readViaRegistries } = require("./via-registries.cjs");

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
  const bytes = Buffer.from(value, "utf8");
  return Buffer.concat([integer(bytes.length), bytes]);
}

function tagged(value) {
  if (Array.isArray(value)) {
    const elements = value.map(tagged);
    const type = elements[0]?.type ?? "end";
    assert.ok(elements.every(element => element.type === type), "Mixed NBT list types");
    return { type: "list", value: { type, value: elements.map(element => element.value) } };
  }
  if (typeof value === "string") return { type: "string", value };
  if (typeof value === "boolean") return { type: "byte", value: Number(value) };
  if (typeof value === "number") {
    return { type: Number.isInteger(value) ? "int" : "double", value };
  }
  assert.ok(value && typeof value === "object", "Unsupported registry value");
  return { type: "compound", value: Object.fromEntries(Object.entries(value)
    .map(([name, child]) => [name, tagged(child)])) };
}

function read(jar, file) {
  const value = readJson(jar, file);
  const named = nbt.writeUncompressed({ ...tagged(value), name: "" }, "big");
  assert.deepEqual([...named.subarray(1, 3)], [0, 0]);
  return Buffer.concat([named.subarray(0, 1), named.subarray(3)]);
}

function readJson(jar, file) {
  return JSON.parse(execFileSync("tar", ["-xOf", jar, file], { encoding: "utf8" }));
}

function archiveFiles(jar) {
  return execFileSync("tar", ["-tf", jar], { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 })
    .split(/\r?\n/);
}

function generate(jar, protocol, registries) {
  const files = archiveFiles(jar);
  const directory = path.resolve(__dirname, "../../crates/protocol/registries", protocol);
  fs.mkdirSync(directory, { recursive: true });
  for (const registry of registries) {
    const prefix = `data/minecraft/${registry}/`;
    const source = files.filter(file => file.startsWith(prefix) && file.endsWith(".json")).sort();
    assert.ok(source.length > 0, `Missing installed ${registry} data`);
    const entries = source.map(file => {
      const key = `minecraft:${file.slice(prefix.length, -5)}`;
      return Buffer.concat([string(key), Buffer.from([1]), read(jar, file)]);
    });
    const packet = Buffer.concat([Buffer.from([7]), string(`minecraft:${registry}`),
      integer(entries.length), ...entries]);
    fs.writeFileSync(path.join(directory, `${registry}.bin`), packet);
  }
}

function tagIds(jar, pathPrefix, file, lookup, visited = new Set()) {
  assert.ok(!visited.has(file), `Circular tag: ${file}`);
  const next = new Set(visited).add(file);
  return readJson(jar, file).values.flatMap(value => {
    const name = typeof value === "string" ? value : value.id;
    if (name.startsWith("#minecraft:")) {
      return tagIds(jar, pathPrefix, `${pathPrefix}${name.slice(11)}.json`, lookup, next);
    }
    const id = lookup.get(name.replace(/^minecraft:/, ""));
    if (id === undefined && value.required === false) return [];
    assert.notEqual(id, undefined, `Unknown registry name: ${name}`);
    return [id];
  });
}

async function generateTags(jar, via) {
  const { blocks, entities, items } = await readViaRegistries(via, "26.4");
  const files = archiveFiles(jar);
  const groups = [
    ["entity_type", entities, /^can_equip_(harness|saddle)\.json$/],
    ["item", items, /^(?:repairs_.+|.+_tool_materials)\.json$/],
    ["block", blocks, /^(?:sword_.+|shears_.+|incorrect_for_.+_tool|mineable\/.+)\.json$/],
  ];
  const output = groups.map(([registry, names, filter]) => {
    const prefix = `data/minecraft/tags/${registry}/`;
    const lookup = new Map(names.map((name, id) => [name, id]));
    const tags = files.filter(file => file.startsWith(prefix) && filter.test(file.slice(prefix.length))).sort();
    assert.ok(tags.length > 0, `Missing installed ${registry} tags`);
    const lines = tags.map(file => {
      const name = file.slice(prefix.length, -5);
      const ids = [...new Set(tagIds(jar, prefix, file, lookup))].sort((a, b) => a - b);
      if (ids.length <= 10) return `        ("minecraft:${name}", &[${ids.join(", ")}]),`;
      const rows = [];
      for (let index = 0; index < ids.length; index += 12) {
        rows.push(`            ${ids.slice(index, index + 12).join(", ")},`);
      }
      return `        ("minecraft:${name}", &[\n${rows.join("\n")}\n        ]),`;
    });
    return `    ("minecraft:${registry}", &[\n${lines.join("\n")}\n    ]),`;
  });
  const file = path.resolve(__dirname, "../../crates/protocol/src/translation/java264/tags/vanilla.rs");
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, "// Generated from vanilla 26.4.1 tags and ViaVersion 5.13.2 registry IDs.\n" +
    "// Regenerate with node tools/protocol/generate-installed-registries.cjs.\n\n" +
    "use super::Defaults;\n\n#[rustfmt::skip]\npub(super) const GROUPS: &[(&str, Defaults)] = &[\n" +
    output.join("\n") + "\n];\n");
}

const [jar, protocol, via] = process.argv.slice(2);
assert.ok(jar && (protocol === "777" || (protocol === "779" && via)),
  "Usage: generate-installed-registries.cjs VANILLA_CLIENT_JAR 777 | 779 VIA_DATA_DIRECTORY");
if (protocol === "777") {
  generate(jar, protocol, ["block_transformer", "decorated_pot_pattern"]);
} else {
  generateTags(jar, via).catch(error => { console.error(error.message); process.exitCode = 1; });
}
