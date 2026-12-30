const assert = require("node:assert/strict");

function schemas(version, phase, direction) {
  const directionTypes = version.protocol[phase][direction].types;
  return {
    names: Object.entries(directionTypes.packet[1][0].type[1].mappings),
    packets: directionTypes.packet[1][1].type[1].fields,
    types: { ...version.protocol.types, ...directionTypes },
  };
}

function references(value, previous, next, checked) {
  if (typeof value === "string") {
    return checked.has(value) || (!Object.hasOwn(previous, value) && !Object.hasOwn(next, value)) ||
      compatible(value, previous, next, checked);
  }
  if (value && typeof value === "object") {
    return Object.values(value).every(entry => references(entry, previous, next, checked));
  }
  return true;
}

function compatible(name, previous, next, checked = new Set()) {
  if (!Object.hasOwn(previous, name) || JSON.stringify(previous[name]) !== JSON.stringify(next[name])) {
    return false;
  }
  checked.add(name);
  return references(previous[name], previous, next, checked);
}

function packetRules(phase, direction, origin, destination) {
  const before = schemas(origin, phase, direction);
  const after = schemas(destination, phase, direction);
  const destinationIds = new Map(after.names.map(([id, packet]) => [packet, id]));
  return before.names.map(([id, name], index) => {
    assert.equal(Number(id), index, `Non-contiguous ${phase} ${direction} packet IDs`);
    const target = destinationIds.get(name);
    if (target === undefined) return { name, target, encoding: "Unmapped" };
    const sameType = before.packets[name] === after.packets[name];
    const sameEncoding = sameType && compatible(before.packets[name], before.types, after.types);
    return { name, target, encoding: sameEncoding ? "Same" : "Rewrite" };
  });
}

module.exports = { packetRules };
