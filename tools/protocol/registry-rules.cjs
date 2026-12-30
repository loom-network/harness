const assert = require("node:assert/strict");

const registries = {
  BLOCKS: "blocksArray",
  ITEMS: "itemsArray",
  ENTITIES: "entitiesArray",
  EFFECTS: "effectsArray",
  PARTICLES: "particlesArray",
  SOUNDS: "soundsArray",
};

function matching(source, target, key = entry => entry.name) {
  const byName = new Map(target.map(entry => [key(entry), entry]));
  assert.equal(byName.size, target.length);
  return source.flatMap(entry => {
    const match = byName.get(key(entry));
    return match ? [[entry, match]] : [];
  });
}

function registryChanges(source, target) {
  let total = 0;
  for (const [name, key] of Object.entries(registries)) {
    if (!source[key] || !target[key]) return undefined;
    const both = matching(source[key], target[key]);
    const entries = source[key].length + target[key].length - 2 * both.length;
    total += entries + both.filter(([from, to]) => {
      if (from.id !== to.id) return true;
      return name === "BLOCKS" && (from.minStateId !== to.minStateId ||
        JSON.stringify(from.states) !== JSON.stringify(to.states));
    }).length;
  }
  return total;
}

module.exports = { matching, registries, registryChanges };
