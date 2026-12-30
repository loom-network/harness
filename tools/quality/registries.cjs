const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const data = require('../../../loom/tools/stress/build/node_modules/minecraft-data')('1.21.1');
const target = path.resolve(__dirname, '../../crates/protocol/registries/767');

fs.mkdirSync(target, { recursive: true });
for (const name of ['items', 'enchantments', 'particles', 'entities', 'effects']) {
  const entries = data[name + 'Array'];
  const lines = [];
  for (let offset = 0; offset < entries.length; offset += 8) {
    const row = entries.slice(offset, offset + 8);
    row.forEach((entry, i) => assert.equal(entry.id, offset + i));
    lines.push(row.map(entry => entry.name).join(' '));
  }
  fs.writeFileSync(path.join(target, name + '.txt'), lines.join('\n') + '\n');
}
