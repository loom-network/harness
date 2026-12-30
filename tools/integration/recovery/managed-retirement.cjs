const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { randomUUID } = require("node:crypto");
const { command, delay, waitFor } = require("../client.cjs");
const { request, status, waitForState } = require("./fixture.cjs");

const idleSeconds = 8;

async function action(server, route, admission) {
  const result = await request(server, route, JSON.stringify(admission));
  assert.equal(result.status, 200);
  assert.equal(await result.json(), "ok");
}

async function verifyRetirement(client, server, original) {
  assert.ok(original.capabilities.includes("instance_retirement"));
  await delay((idleSeconds + 1) * 1000);
  const occupied = await status(server);
  assert.equal(occupied.boot, original.boot);
  assert.deepEqual(occupied.online, [client.uuid]);

  const admission = {
    boot: original.boot,
    ticket: randomUUID(),
    session: randomUUID(),
    generation: 1,
    player: randomUUID(),
    name: "ManagedHeldSlot",
    properties: [],
    region: -1,
  };
  await action(server, "/reserve", admission);
  await command(client, "server hub", "Connected to hub");
  await delay((idleSeconds + 1) * 1000);
  const reserved = await status(server);
  assert.equal(reserved.boot, original.boot);
  assert.equal(reserved.players, 0);
  assert.equal(reserved.reserved, 1);
  assert.equal(reserved.draining, false);
  await action(server, "/cancel", admission);

  const exit = path.join(server.dir, "fixture-exit");
  await waitForState("graceful managed retirement", () => fs.existsSync(exit));
  assert.equal(fs.readFileSync(exit, "utf8"), "0");
  assert.ok(fs.existsSync(path.join(server.dir, "world", "level.dat")));
  await assert.rejects(status(server));
  fs.unlinkSync(exit);
  await delay(3500);

  await Promise.all([
    command(client, "server games", "games is starting"),
    waitFor(client, "Connected to survival", 120000),
  ]);
  const restarted = await waitForState("retired instance restart", async () => {
    const health = await status(server).catch(() => undefined);
    return health?.ready && health;
  }, 120000);
  assert.notEqual(restarted.boot, original.boot);
  console.log("Idle retirement waited for active players and a reserved slot, saved, and restarted");
}

module.exports = { idleSeconds, verifyRetirement };
