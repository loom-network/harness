const assert = require("node:assert/strict");
const { test } = require("node:test");
const { blockStates } = require("./block-state-rules.cjs");
const { releases, schema } = require("./protocol-data.cjs");

test("migrates note block state properties across the 26.1 registry change", () => {
  const previous = schema(releases.find(release => release.protocol === 774));
  const next = schema(releases.find(release => release.protocol === 775));
  const from = previous.blocksByName.note_block.minStateId;
  const to = next.blocksByName.note_block.minStateId;
  const fromZombie = from + 16 * 50;
  const toZombie = to + 20 * 50;
  const toTrumpet = to + 16 * 50;
  const noteAndPower = 17 * 2;

  const upgrade = new Map(blockStates(previous, next));
  const downgrade = new Map(blockStates(next, previous));
  assert.equal(upgrade.get(fromZombie + noteAndPower), toZombie + noteAndPower);
  assert.equal(downgrade.get(toZombie + noteAndPower), fromZombie + noteAndPower);
  assert.equal(downgrade.get(toTrumpet + noteAndPower), from + noteAndPower);
});
