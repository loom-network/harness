const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");

function integers(bytes) {
  const values = [];
  let value = 0;
  let shift = 0;
  for (const signed of bytes) {
    const byte = signed & 255;
    value += (byte & 127) * 2 ** shift;
    assert.ok(value <= 0xffffffff && shift < 35, "Invalid registry integer");
    if (byte < 128) {
      values.push(value);
      value = 0;
      shift = 0;
    } else {
      shift += 7;
    }
  }
  assert.equal(shift, 0, "Truncated registry integer");
  return values;
}

function signedDelta(value) {
  return (value >>> 1) ^ -(value & 1);
}

function indexes(table) {
  assert.ok(Number.isInteger(table.size) && table.size >= 0, "Invalid registry size");
  if (table.id === 3) return Array.from({ length: table.size }, (_, index) => index);
  assert.ok([0, 1, 2].includes(table.id), "Unknown ViaVersion registry encoding");

  const values = integers(table.val);
  let destination = 0;
  if (table.id === 0) {
    assert.equal(values.length, table.size, "Invalid registry entry count");
    return values.map(delta => destination += signedDelta(delta));
  }

  assert.equal(values.length % 2, 0, "Incomplete registry index pair");
  const output = Array.from({ length: table.size }, (_, index) =>
    table.nofill === undefined ? index : -1);
  let index = -1;
  for (let offset = 0; offset < values.length; offset += 2) {
    index += values[offset] + 1;
    destination += signedDelta(values[offset + 1]);
    assert.ok(index < table.size, "Registry index exceeds its size");
    if (table.id === 1) {
      const end = offset + 2 === values.length ? table.size : index + values[offset + 2] + 1;
      assert.ok(end <= table.size, "Registry interval exceeds its size");
      for (let id = index; id < end; id++) output[id] = destination + id - index;
    } else {
      output[index] = destination;
    }
  }
  return output;
}

async function read(file) {
  return nbt.simplify((await nbt.parse(await fs.readFile(file))).parsed);
}

// Reads immutable ViaVersion registry metadata. The result is indexed by each wire registry ID.
async function readViaRegistries(directory, release) {
  const [global, data] = await Promise.all([
    read(path.join(directory, "identifier-table.nbt")),
    read(path.join(directory, `identifiers-${release}.nbt`)),
  ]);
  assert.equal(data.version, 2, "Use version 2 registry data");
  return Object.fromEntries(Object.entries(data).filter(([key]) => key !== "version")
    .map(([key, table]) => [key, indexes(table).map(index => {
      const name = global[key]?.[index];
      assert.equal(typeof name, "string", `Missing ${key} identifier ${index}`);
      return name;
    })]));
}

async function readViaMappings(directory, from, to) {
  const data = await read(path.join(directory, `mappings-${from}to${to}.nbt`));
  assert.equal(data.version, 2, "Use version 2 registry data");
  return Object.fromEntries(Object.entries(data).filter(([, table]) => Number.isInteger(table?.id))
    .map(([key, table]) => [key, { ids: indexes(table), mappedSize: table.mappedSize }]));
}

if (require.main === module) {
  const [directory, release] = process.argv.slice(2);
  readViaRegistries(directory, release).then(result => console.log(JSON.stringify(result)))
    .catch(error => { console.error(error.message); process.exitCode = 1; });
}

module.exports = { indexes, readViaMappings, readViaRegistries };
