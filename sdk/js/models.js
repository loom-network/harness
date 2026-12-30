import { populate } from "./relations.js";

const schemas = new WeakMap();
const declarations = new WeakMap();
const names = new Set();

export function fieldOptions(target, name) {
  if (!declarations.has(target)) declarations.set(target, new Map());
  const fields = declarations.get(target);
  if (!fields.has(name)) fields.set(name, {});
  return fields.get(name);
}

export function Id(target, name) {
  Object.assign(fieldOptions(target, name), { id: true, type: "string", required: true });
}

export function Field(options = {}) {
  return (target, name) => {
    Object.assign(fieldOptions(target, name), options);
  };
}

export function Index(target, name) {
  fieldOptions(target, name).index = true;
}

export function Unique(target, name) {
  fieldOptions(target, name).unique = true;
}

export function Model(collection) {
  return (Type) => {
    const fields = declarations.get(Type.prototype) ?? new Map();
    const ids = [...fields].filter(([, options]) => options.id);
    if (ids.length !== 1 || names.has(collection) || !/^[a-zA-Z0-9_-]{1,64}$/.test(collection)) {
      throw new TypeError("Expected a unique model name and one @Id");
    }
    const aliases = new Set();
    for (const [name, options] of fields) {
      if (!options.ref) continue;
      const alias = options.as ?? name.replace(/Id$/, "");
      if (
        aliases.has(alias) ||
        fields.has(alias) ||
        !/^[a-zA-Z_][a-zA-Z0-9_]*$/.test(alias) ||
        alias === "__proto__"
      ) {
        throw new TypeError("Reference needs a separate property name");
      }
      aliases.add(alias);
    }
    names.add(collection);
    schemas.set(Type, { collection, fields, id: ids[0][0] });
  };
}

function validate(name, value, options) {
  if (value == null) {
    if (options.required) throw new TypeError("Missing required field " + name);
    return;
  }
  const type = options.type;
  const valid =
    type === undefined ||
    type === "json" ||
    (type === "integer"
      ? Number.isSafeInteger(value)
      : type === "array"
        ? Array.isArray(value)
        : type === "object"
          ? typeof value === "object" && !Array.isArray(value)
          : type === "number"
            ? Number.isFinite(value)
            : typeof value === type);
  if (!valid || (options.values && !options.values.includes(value))) {
    throw new TypeError("Invalid field " + name);
  }
  const size = typeof value === "string" || Array.isArray(value) ? value.length : value;
  if (
    (options.min !== undefined && size < options.min) ||
    (options.max !== undefined && size > options.max)
  ) {
    throw new RangeError("Field outside bounds " + name);
  }
}

function serialize(schema, object) {
  const value = {};
  for (const [name, options] of schema.fields) {
    const data = object[name] === undefined ? options.default : object[name];
    validate(name, data, options);
    if (data !== undefined) value[name] = data;
  }
  return JSON.parse(JSON.stringify(value));
}

export function modelSchema(Type) {
  const schema = schemas.get(Type);
  if (!schema) throw new TypeError("Expected a decorated model");
  return schema;
}

export function repository(Type, output, read) {
  const schema = modelSchema(Type);
  const { collection, id, fields } = schema;
  const indexes = [...fields]
    .filter(([, options]) => options.index || options.unique)
    .map(([field, options]) => ({ field, unique: !!options.unique }));
  const hydrate = (value) => Object.assign(new Type(), value);
  const query = async (request) => {
    if (!read) throw new Error("Storage not granted");
    return JSON.parse(await read(JSON.stringify({ collection, indexes, ...request })));
  };
  const pending = (name, key) =>
    output.documents?.findLast((doc) => doc.collection === name && doc.id === key);
  const includeRows = (rows, include) => populate(schema, rows, include, query, pending);
  function stage(key, value, ttl, insert = false) {
    if (typeof key !== "string" || !key) throw new TypeError("Missing model ID");
    (output.documents ??= []).push({ collection, id: key, value, ttl, insert, indexes });
  }
  async function findById(key, options = {}) {
    const staged = pending(collection, key);
    const row = staged ? staged.value : (await query({ id: key }))[0];
    if (!row) return undefined;
    return (await includeRows([hydrate(row)], options.include))[0];
  }
  return {
    create(data) {
      return hydrate(data);
    },
    findById,
    async findByIds(keys, options = {}) {
      const unique = [...new Set(keys)];
      const rows = [];
      for (let start = 0; start < unique.length; start += 256) {
        const ids = unique.slice(start, start + 256);
        const fetched = await query({ ids, limit: 256 });
        const values = new Map(fetched.map((value) => [value[id], value]));
        for (const key of ids) {
          const staged = pending(collection, key);
          const value = staged ? staged.value : values.get(key);
          if (value) rows.push(hydrate(value));
        }
      }
      return includeRows(rows, options.include);
    },
    async find(filter = {}, { include, ...options } = {}) {
      const rows = await query({ ...options, filter });
      return includeRows(rows.map(hydrate), include);
    },
    async findOne(filter = {}, options = {}) {
      const [row] = await query({ filter, limit: 1 });
      if (!row) return undefined;
      return (await includeRows([hydrate(row)], options.include))[0];
    },
    async populate(model, include) {
      return (await includeRows([model], include))[0];
    },
    count(filter = {}) {
      return query({ filter, count: true });
    },
    insert(object, options = {}) {
      const value = serialize(schema, object);
      stage(value[id], value, options.ttl, true);
      return hydrate(value);
    },
    save(object, options = {}) {
      const value = serialize(schema, object);
      stage(value[id], value, options.ttl);
      return hydrate(value);
    },
    async update(key, patch) {
      const existing = await findById(key);
      if (!existing) return undefined;
      if (id in patch && patch[id] !== key) throw new Error("Cannot modify a model ID");
      const value = serialize(schema, Object.assign(existing, patch));
      stage(key, value);
      return hydrate(value);
    },
    delete(key) {
      stage(key, null);
    },
  };
}
