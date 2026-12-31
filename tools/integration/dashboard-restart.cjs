const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { connect, waitFor } = require("./client.cjs");
const { prepare } = require("./fixture.cjs");
const { status, waitForState } = require("./recovery/fixture.cjs");

function configure(config, root) {
  const server = prepare("managed", 25658, false);
  const runtime = process.env.HARNESS_TEST_LOOM_RUNTIME ||
    path.join("..", "loom", "engine-patches", "build", "runtime-1.21.1");
  const launcher = "loom-1.21.1.jar";
  for (const file of [launcher, ".fabric/remappedJars/minecraft-1.21.1-0.16.14/server-intermediary.jar"]) {
    const dest = path.join(server.dir, file);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.copyFileSync(path.join(runtime, file), dest);
  }
  const wrapper = path.join(__dirname, "recovery", "managed-launch.cjs");
  return { server, config: config.replace("[hosts]", '[hosts]\n"managed.test" = "managed"') + [
    "", "[servers.managed]", 'address = "127.0.0.1:25658"', 'control = "127.0.0.1:25668"',
    `secret = ${JSON.stringify(server.secret)}`, "[servers.managed.on_demand]",
    `executable = ${JSON.stringify(process.execPath)}`, 'idle_seconds = 0',
    `arguments = ${JSON.stringify([wrapper, server.id, launcher])}`,
    `directory = ${JSON.stringify(path.relative(root, server.dir))}`, "",
  ].join("\n") };
}

async function verify(call, server) {
  const cold = connect("ColdPanel", "managed.test", 25655, true);
  cold.on("error", () => {});
  try {
    await waitForState("cold route to launch", async () => (await status(server).catch(() => null))?.ready, 120000);
  } finally {
    cold.end();
  }
  const guest = connect("RestartGuest", "managed.test", 25655, true);
  try {
    await waitFor(guest, "Connected to managed");
    await call("action", { type: "drain", server: server.id });
    const current = await call("maintenance/managed");
    assert.ok(current.ready && current.draining && current.managed);
    assert.equal(current.players, 1);
    await call("action", { type: "restart-managed", server: server.id, boot: current.boot }, 400);
  } finally {
    guest.end();
  }
  const previous = await waitForState("Loom to clear all admissions", async () => {
    const health = await call("maintenance/managed");
    return health.players === 0 && health.reserved === 0 && health;
  });
  const action = { type: "restart-managed", server: server.id, boot: previous.boot };
  await call("action", { ...action, boot: "00000000-0000-4000-8000-000000000001" }, 400);
  const restarted = await call("action", action);
  assert.notEqual(restarted.boot, previous.boot);
  const health = await call("maintenance/managed");
  assert.equal(health.boot, restarted.boot);
  assert.ok(health.ready && !health.draining);
  const arrivals = connect("AfterRestart", "managed.test", 25655, true);
  try {
    await waitFor(arrivals, "Connected to managed");
  } finally {
    arrivals.end();
  }
  assert.ok((await call("audit")).some((row) => row.action === "restart-managed" && row.success));
  console.log("Managed Loom restart rejected stale and occupied boots, then started a ready new boot");
}

async function cleanup(server) {
  if (!server) return;
  const exit = path.join(server.dir, "fixture-exit");
  const before = fs.existsSync(exit) ? fs.statSync(exit).mtimeMs : 0;
  fs.writeFileSync(path.join(server.dir, "fixture-stop"), "stop\n");
  if (!fs.existsSync(path.join(server.dir, "fixture-launches"))) return;
  await waitForState("managed fixture exit", () => fs.existsSync(exit) && fs.statSync(exit).mtimeMs > before, 50000);
}

module.exports = { configure, verify, cleanup };
