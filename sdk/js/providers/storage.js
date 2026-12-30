import { randomUUID } from "node:crypto";

function keyOf(namespace, key) {
  if (!/^[a-z0-9_.-]{1,48}$/.test(namespace) || !/^[a-zA-Z0-9_.:/-]{1,120}$/.test(key)) {
    throw new Error("Invalid store key");
  }
  return namespace + "/" + key;
}

function record(value, ttl) {
  if (ttl !== undefined && (!Number.isSafeInteger(ttl) || ttl < 1 || ttl > 31536000)) {
    throw new Error("Invalid expiration");
  }
  const data = JSON.stringify({
    value,
    expires: ttl ? Date.now() + ttl * 1000 : null,
    revision: randomUUID(),
  });
  if (data.length > 32768 || value === undefined) throw new Error("Invalid store value");
  return data;
}

export function store(namespace, driver) {
  return {
    async get(key) {
      const entry = await driver.read(keyOf(namespace, key));
      if (!entry) return undefined;
      const record = JSON.parse(entry);
      return record.expires && record.expires <= Date.now() ? undefined : record.value;
    },
    async set(key, value, ttl) {
      const data = record(value, ttl);
      await driver.write(keyOf(namespace, key), data, ttl);
    },
    async delete(key) {
      await driver.remove(keyOf(namespace, key));
    },
    close: () => driver.close(),
  };
}

export async function sqlite(file, namespace) {
  const { DatabaseSync } = await import("node:sqlite");
  const db = new DatabaseSync(file);
  db.exec("CREATE TABLE IF NOT EXISTS harness_kv (id TEXT PRIMARY KEY, value TEXT NOT NULL)");
  const read = db.prepare("SELECT value FROM harness_kv WHERE id = ?");
  const write = db.prepare(
    "INSERT INTO harness_kv (id,value) VALUES (?,?) ON CONFLICT(id) DO UPDATE SET value=excluded.value",
  );
  const remove = db.prepare("DELETE FROM harness_kv WHERE id = ?");
  return store(namespace, {
    read: (key) => read.get(key)?.value,
    write: (key, data) => write.run(key, data),
    remove: (key) => remove.run(key),
    close: () => db.close(),
  });
}

export async function postgres(pool, namespace) {
  await pool.query(
    "CREATE TABLE IF NOT EXISTS harness_kv (id TEXT PRIMARY KEY, value TEXT NOT NULL)",
  );
  return store(namespace, {
    read: async (key) =>
      (await pool.query("SELECT value FROM harness_kv WHERE id=$1", [key])).rows[0]?.value,
    write: (key, data) =>
      pool.query(
        "INSERT INTO harness_kv (id,value) VALUES ($1,$2) ON CONFLICT(id) DO UPDATE SET value=excluded.value",
        [key, data],
      ),
    remove: (key) => pool.query("DELETE FROM harness_kv WHERE id=$1", [key]),
    close: () => pool.end(),
  });
}

export async function mysql(pool, namespace) {
  await pool.execute(
    "CREATE TABLE IF NOT EXISTS harness_kv (id VARBINARY(192) PRIMARY KEY, value MEDIUMTEXT NOT NULL)",
  );
  return store(namespace, {
    read: async (key) =>
      (await pool.execute("SELECT value FROM harness_kv WHERE id=?", [key]))[0][0]?.value,
    write: (key, data) =>
      pool.execute(
        "INSERT INTO harness_kv (id,value) VALUES (?,?) ON DUPLICATE KEY UPDATE value=?",
        [key, data, data],
      ),
    remove: (key) => pool.execute("DELETE FROM harness_kv WHERE id=?", [key]),
    close: () => pool.end(),
  });
}

export function redis(client, namespace) {
  return store(namespace, {
    read: (key) => client.get(key),
    write: (key, data, ttl) => client.set(key, data, ttl ? { EX: ttl } : undefined),
    remove: (key) => client.del(key),
    close: () => client.quit(),
  });
}

export function mongo(collection, namespace) {
  return store(namespace, {
    read: async (key) => (await collection.findOne({ _id: key }))?.value,
    write: (key, data) =>
      collection.updateOne({ _id: key }, { $set: { value: data } }, { upsert: true }),
    remove: (key) => collection.deleteOne({ _id: key }),
    close: () => {},
  });
}
