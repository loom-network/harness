const assert = require("node:assert/strict");
const { connect, delay, waitFor } = require("./client.cjs");

let onDrain;
let reopenCount = 0;
let healthPausedUntil = 0;

function intercept(req, res, response) {
  if (req.url === "/health" && Date.now() < healthPausedUntil) {
    response.resume();
    res.writeHead(503).end();
    return true;
  }
  if (req.url === "/reopen") reopenCount++;
  if (req.url !== "/drain" || response.statusCode !== 200 || !onDrain) return false;
  const reply = onDrain;
  onDrain = undefined;
  response.resume();
  reply(res);
  return true;
}

async function verify(call, playerId) {
  const drain = (status = 200) => call("action", { type: "drain", server: "hub" }, status);
  const reopen = () => call("action", { type: "reopen", server: "hub" });
  const reopenBefore = reopenCount;
  let release;
  const drainApplied = new Promise((resolve) => {
    onDrain = (response) => {
      release = () => response.writeHead(503).end();
      resolve();
    };
  });
  const draining = drain();
  await Promise.race([
    drainApplied,
    draining.then(() => assert.fail("Expected the drain response to be held")),
  ]);
  const reopening = reopen();
  try {
    await delay(650);
    assert.equal(reopenCount, reopenBefore, "Reopen passed an in-flight drain");
  } finally {
    release();
    await Promise.allSettled([draining, reopening]);
  }
  await Promise.all([draining, reopening]);
  assert.equal((await call("snapshot")).servers.find((s) => s.id === "hub").draining, false);

  // Loom applies the drain, but the proxy loses both the reply and its first health check.
  onDrain = (response) => {
    healthPausedUntil = Date.now() + 1000;
    response.writeHead(503).end();
  };
  await drain(503);
  await delay(6000);
  const status = await call("snapshot");
  assert.ok(status.servers.find((s) => s.id === "hub").draining);
  assert.equal(status.players.find((p) => p.id === playerId).server, "hub");
  const maintenance = await call("maintenance/hub");
  assert.equal(maintenance.managed, false);
  assert.ok(maintenance.players > 0);
  await call("action", { type: "restart-managed", server: "hub", boot: maintenance.boot }, 400);
  const newcomer = connect("DrainJoin", "default.test", 25655, true);
  try {
    await waitFor(newcomer, "Connected to survival");
  } finally {
    newcomer.end();
  }
  const deadline = Date.now() + 12000;
  for (;;) {
    const target = (await call("snapshot")).servers.find((s) => s.id === "survival");
    if (target.ready && target.players === 0 && target.reserved === 0) break;
    assert.ok(Date.now() < deadline, "The test join left a destination reservation");
    await delay(250);
  }
  console.log("Drain and reopen serialized. An unconfirmed drain held players and routed a new join.");
}

module.exports = { intercept, verify };
