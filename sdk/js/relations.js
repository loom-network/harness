import { fieldOptions, modelSchema } from "./models.js";

export function ref(target, options = {}) {
  return { type: "string", ref: target, ...options };
}

export function Ref(target, options = {}) {
  return (prototype, key) => {
    const metadata = fieldOptions(prototype, key);
    Object.assign(metadata, ref(target, options));
  };
}

function relation(schema, name) {
  for (const [key, options] of schema.fields) {
    if (!options.ref) continue;
    const alias = options.as ?? key.replace(/Id$/, "");
    if (alias !== name) continue;
    const model = options.ref.prototype ? options.ref : options.ref();
    return { key, model, schema: modelSchema(model) };
  }
  throw new TypeError("Unknown model relation " + name);
}

export async function populate(schema, rows, include, query, pending, depth = 0) {
  if (!include || !rows.length) return rows;
  if (depth >= 4) throw new RangeError("Maximum relation depth exceeded");
  for (const [name, selection] of Object.entries(include)) {
    if (!selection) continue;
    const target = relation(schema, name);
    const keys = [...new Set(rows.map((row) => row[target.key]).filter((id) => id != null))];
    if (keys.length > 256) throw new RangeError("Too many reference IDs");
    const fetched = keys.length
      ? await query({ collection: target.schema.collection, ids: keys, limit: 256 })
      : [];
    const records = new Map(fetched.map((value) => [value[target.schema.id], value]));
    for (const key of keys) {
      const change = pending(target.schema.collection, key);
      if (change) records.set(key, change.value);
    }
    const related = [];
    for (const row of rows) {
      const value = records.get(row[target.key]);
      row[name] = value ? Object.assign(new target.model(), value) : null;
      if (row[name]) related.push(row[name]);
    }
    if (selection !== true) {
      await populate(target.schema, related, selection.include, query, pending, depth + 1);
    }
  }
  return rows;
}
