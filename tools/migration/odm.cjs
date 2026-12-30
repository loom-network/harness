const { DatabaseSync, backup } = require("node:sqlite");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const models = require("./models.cjs");

function convert(db, namespace, transform) {
  const read = db.prepare("SELECT record_key,payload FROM harness_records WHERE namespace=?");
  const rows = new Map(read.all(namespace).map((row) => [row.record_key, JSON.parse(row.payload)]));
  const legacy = new Map(
    [...rows].filter(([key]) => !key.startsWith("document/") && !key.startsWith("index/")),
  );
  if (!legacy.size) return;
  const records = new Map();
  function put(key, value, expires = null) {
    assert.ok(!records.has(key) && !rows.has(key), "Conflicting record in " + namespace);
    const payload = JSON.stringify({ value, expires });
    assert.ok(Buffer.byteLength(payload) <= 65536, "Oversize document in " + namespace);
    records.set(key, payload);
  }
  function write(collection, value, expires) {
    const id = value.id ?? value.accountId;
    assert.match(id, /^[A-Za-z0-9_.-]{1,96}$/);
    put("document/" + collection + "/" + id, value, expires);
  }
  transform(legacy, write, put);
  const remove = db.prepare("DELETE FROM harness_records WHERE namespace=? AND record_key=?");
  const insert = db.prepare(
    "INSERT INTO harness_records (namespace, record_key, payload) VALUES (?,?,?)",
  );
  for (const key of legacy.keys()) remove.run(namespace, key);
  for (const [key, payload] of records) insert.run(namespace, key, payload);
  db.prepare("UPDATE harness_revisions SET revision=revision+1 WHERE namespace=?").run(namespace);
  assert.equal(read.all(namespace).length, rows.size - legacy.size + records.size);
  console.log(
    namespace + " converted " + legacy.size + " legacy records into " + records.size + " rows",
  );
}

async function migrate(source, target, namespace = "harness") {
  assert.ok(source && target && !fs.existsSync(target), "Use a new output file");
  const original = new DatabaseSync(source, { readOnly: true });
  try {
    await backup(original, target);
  } finally {
    original.close();
  }
  const db = new DatabaseSync(target);
  try {
    db.exec("BEGIN IMMEDIATE");
    for (const [name, transform] of Object.entries(models)) {
      convert(db, namespace + "/" + name, transform);
    }
    assert.equal(db.prepare("PRAGMA integrity_check").get().integrity_check, "ok");
    db.exec("COMMIT");
  } catch (error) {
    db.exec("ROLLBACK");
    throw error;
  } finally {
    db.close();
  }
}

if (require.main === module) {
  migrate(...process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
module.exports = { migrate };
