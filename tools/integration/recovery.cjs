const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { connect, waitFor } = require("./client.cjs");
const { adminPort, crash, consoleCommand, createFixture, delay, history, names, proxyPort, ready,
  serveProxy, start, status, stop, waitForState } = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");
const { clustered } = require("./recovery/cluster.cjs");

const deadline = (ms = 12000) => AbortSignal.timeout(ms);
function bounded(promise, name) {
  const signal = deadline();
  return new Promise((resolve, reject) => {
    const expired = () => reject(new Error("Timed out at " + name));
    signal.addEventListener("abort", expired, { once: true });
    promise.then(resolve, reject).finally(() => signal.removeEventListener("abort", expired));
  });
}

async function snapshot(fixture, player) {
  const file = path.join(fixture.state, "survival", player + ".nbt");
  return nbt.simplify((await nbt.parse(fs.readFileSync(file))).parsed);
}

function holdConfiguration(client) {
  const write = client.write.bind(client);
  client.write = (name, fields) => {
    if (name !== "configuration_acknowledged") write(name, fields);
  };
  return once(client, "start_configuration", { signal: deadline() });
}

async function verifyOwner(fixture, player, expected) {
  for (const name of names) {
    const health = await status(fixture.servers[name]);
    assert.equal(health.online.includes(player), name === expected, name + " ownership");
    assert.equal(health.reserved, 0, name + " reservations");
  }
  const saved = await snapshot(fixture, player);
  assert.equal(saved.server, expected);
  assert.equal(saved.data.level, 13);
  const items = saved.data.items.map(({ Slot, id, count, components }) =>
    [Slot, id, count, components ?? {}]);
  assert.deepEqual(items, [
    [0, "minecraft:diamond", 7, {}],
    [1, "minecraft:diamond_pickaxe", 1, { "minecraft:damage": 73 }],
    [100, "minecraft:iron_boots", 1, { "minecraft:damage": 11 }],
  ]);
}

async function seedInventory(hub, username) {
  await consoleCommand(hub, `item replace entity ${username} hotbar.0 with minecraft:diamond 7`);
  await consoleCommand(hub,
    `item replace entity ${username} hotbar.1 with minecraft:diamond_pickaxe[minecraft:damage=73]`);
  await consoleCommand(hub,
    `item replace entity ${username} armor.feet with minecraft:iron_boots[minecraft:damage=11]`);
  await consoleCommand(hub, `experience set ${username} 13 levels`);
}

async function scenario(fixture, relays, step, index, cluster) {
  const username = "Handoff" + index;
  let proxy = await (cluster ? cluster.openSource() : serveProxy(fixture.file, fixture.env));
  let client;
  let hold;
  try {
    client = connect(username, "hub.test", proxyPort, true);
    await waitFor(client, "Connected to hub");
    const player = client.uuid;
    await seedInventory(fixture.servers.hub, username);

    if (step.accepted) {
      const switched = waitFor(client, "Connected to survival");
      client.write("chat_command", { command: "server survival" });
      await switched;
    } else {
      const checkpoint = step.route
        ? bounded(relays[step.server].pause(step.route), step.name)
        : holdConfiguration(client);
      client.write("chat_command", { command: "server survival" });
      hold = await checkpoint;
      if (step.route) {
        assert.equal(hold.code, 200);
        assert.equal(JSON.parse(hold.text), "ok");
      }
    }

    const route = () => {
      if (cluster) return cluster.route(player);
      const file = path.join(fixture.journal, player + ".json");
      return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, "utf8")) : undefined;
    };
    const record = route();
    assert.equal(record.active.server, step.expected);
    const pending = step.expected === "hub" && step.route !== "/checkpoint" ? "survival" : undefined;
    assert.equal(record.pending?.server, pending);
    const traceId = (record.pending ?? record.active).trace_id;
    assert.match(traceId, /^[a-f0-9-]{36}$/);
    if (step.kill) {
      const server = fixture.servers[step.kill];
      const before = (await status(server)).boot;
      // Pin the decision at the selected checkpoint before Loom can trigger another transfer.
      if (!step.keepProxy) await crash(proxy);
      await crash(server.child);
      hold?.close?.();
      client.end();
      start(server);
      await ready(server, before);
    } else {
      await crash(proxy);
      hold?.close?.();
    }
    client.end();
    if (cluster) {
      await cluster.rejectsDuplicate(username);
      if (step.restartCoordinator) await cluster.restartCoordinator();
      await cluster.waitForLease(player);
    } else if (!step.keepProxy) {
      proxy = await serveProxy(fixture.file, fixture.env);
    }
    const reconnectHost = step.expected === "hub" ? "survival.test" : "hub.test";
    client = connect(username, reconnectHost, cluster?.replacementPort ?? proxyPort, true);
    await waitFor(client, "Connected to " + step.expected);
    await verifyOwner(fixture, player, step.expected);
    const records = await history(player, cluster?.replacementAdminPort ?? adminPort, fixture.env);
    const recovered = records.find(record => record.recovered_from === traceId);
    assert.equal(recovered?.destination, step.expected, `Missing recovery trace ${traceId}`);
    assert.ok(recovered.stages.some(stage => stage.name === "handoff reconciliation"));
    console.log(step.name + " recovered to " + step.expected + " with exact inventory and zero reservations");
    client.end();
    await waitForState("ordinary disconnect cleanup", async () => {
      const health = await status(fixture.servers[step.expected]);
      return !health.online.includes(player) && !route();
    });
  } finally {
    hold?.close?.();
    client?.end();
    await crash(proxy);
  }
}

async function verifyLiveRollback(fixture, relays) {
  const username = "HandoffRollback";
  const proxy = await serveProxy(fixture.file, fixture.env);
  const client = connect(username, "hub.test", proxyPort, true);
  const destination = fixture.servers.survival;
  let hold;
  try {
    await waitFor(client, "Connected to hub");
    await seedInventory(fixture.servers.hub, username);
    const before = (await status(destination)).boot;
    const staged = bounded(relays.survival.pause("/commit"), "destination preparation");
    client.write("chat_command", { command: "server survival" });
    hold = await staged;
    assert.equal(hold.code, 200);
    assert.equal(JSON.parse(hold.text), "ok");
    const rolledBack = waitFor(client, "still on hub");
    await crash(destination.child);
    hold.close();
    await rolledBack;
    start(destination);
    await ready(destination, before);
    await verifyOwner(fixture, client.uuid, "hub");
    console.log("Destination crash during preparation left the connected player on hub");
  } finally {
    hold?.close();
    client.end();
    await crash(proxy);
  }
}

async function run() {
  const sourceReleased = {
    name: "Proxy killed after source release", server: "hub", route: "/release", expected: "hub",
  };
  const ownershipCommitted = { name: "Proxy killed after ownership commit", expected: "survival" };
  const steps = [
    { name: "Destination killed after ownership commit", expected: "survival", kill: "survival", keepProxy: true },
    { name: "Destination and proxy killed after destination activation", expected: "survival", accepted: true, kill: "survival" },
    { name: "Proxy killed after reservation", server: "survival", route: "/reserve", expected: "hub" },
    { name: "Proxy killed after destination preparation", server: "survival", route: "/commit", expected: "hub" },
    sourceReleased,
    ownershipCommitted,
    { name: "Proxy killed after destination activation", expected: "survival", accepted: true },
    { name: "Source and proxy killed after destination preparation", server: "survival", route: "/commit", expected: "hub", kill: "hub" },
    { name: "Destination and proxy killed after ownership commit", expected: "survival", kill: "survival" },
    { name: "Source and proxy killed after source checkpoint", server: "hub", route: "/checkpoint", expected: "hub", kill: "hub" },
    { name: "Destination and proxy killed after reservation", server: "survival", route: "/reserve", expected: "hub", kill: "survival" },
    { name: "Source and proxy killed after source release", server: "hub", route: "/release", expected: "hub", kill: "hub" },
  ];
  const fixture = createFixture();
  const cluster = process.env.HARNESS_RECOVERY_CLUSTER === "1" ? clustered(fixture) : null;
  const scenarios = cluster
    ? [sourceReleased, { ...ownershipCommitted, restartCoordinator: true }]
    : steps;
  const relays = {};
  try {
    for (const name of names) {
      relays[name] = await relay(fixture.servers[name]);
      start(fixture.servers[name]);
    }
    for (const server of Object.values(fixture.servers)) {
      const health = await ready(server);
      assert.ok(health.capabilities.includes("handoff_checkpoint"));
      assert.ok(health.stateProfile.startsWith("survival:"));
    }
    if (cluster) await cluster.start();
    else await verifyLiveRollback(fixture, relays);
    for (let index = 0; index < scenarios.length; index++) {
      await scenario(fixture, relays, scenarios[index], index, cluster);
      await delay(200);
    }
  } finally {
    if (cluster) await cluster.stop();
    for (const server of Object.values(fixture.servers)) {
      if (server.child) await stop(server);
    }
    for (const service of Object.values(relays)) service.close();
  }
}

run().catch((error) => { console.error(error); process.exitCode = 1; });
