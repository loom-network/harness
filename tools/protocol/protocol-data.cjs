const assert = require("node:assert/strict");
const path = require("node:path");

const modulePath = path.resolve(process.argv[2] ??
  "../loom/tools/stress/build/node_modules/minecraft-data");
const version = require(path.join(modulePath, "package.json")).version;
assert.equal(version, "3.120.0", "Use the pinned minecraft-data definitions");
const data = require(modulePath);
const backend = data("1.21.1");
const client = data("1.21.6");
assert.equal(backend.version.version, 767);
assert.equal(client.version.version, 771);

module.exports = { backend, client, version };
