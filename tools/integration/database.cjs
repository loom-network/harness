const { DatabaseSync } = require("node:sqlite");
const path = require("node:path");

function records(dir, owner) {
  const db = new DatabaseSync(path.join(dir, "addons/data/harness.sqlite"), { readOnly: true });
  try {
    const rows = db
      .prepare("SELECT record_key, payload FROM harness_records WHERE namespace = ?")
      .all("harness/" + owner);
    return Object.fromEntries(rows.map((row) => [row.record_key, JSON.parse(row.payload)]));
  } finally {
    db.close();
  }
}

module.exports = { records };
