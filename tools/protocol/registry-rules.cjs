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

function ranges(pairs) {
  const sorted = pairs.toSorted(([a], [b]) => a - b);
  const spans = [];
  for (const [source, target] of sorted) {
    assert.ok(source >= 0 && source <= 65535 && target >= 0 && target <= 65535);
    const current = spans.at(-1);
    assert.ok(!current || source > current[1], "Duplicate registry ID");
    if (current && source === current[1] + 1 && target === current[2] + source - current[0]) {
      current[1] = source;
    } else {
      spans.push([source, source, target]);
    }
  }
  return spans;
}

function rustRanges(name, spans) {
  const lines = spans.map(([first, last, target]) => `    (${first}, ${last}, ${target}),`);
  return `#[rustfmt::skip]\npub(super) const ${name}: &[Range] = &[\n${lines.join("\n")}\n];\n`;
}

function rustTable(name, pairs) {
  return rustRanges(name, ranges(pairs));
}

module.exports = { matching, ranges, registries, registryChanges, rustRanges, rustTable };
