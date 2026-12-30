const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { connect, waitFor } = require("./client.cjs");
const { crash, consoleCommand, createFixture, delay, names, proxyPort, ready, serveProxy, start,
  status, stop, waitForState } = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");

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
  assert.equal(saved.data.items.filter(item => item.id === "minecraft:diamond").length, 1);
  assert.ok(saved.data.items.some(item => item.id === "minecraft:diamond" && item.count === 7));
}

async function scenario(fixture, relays, step, index) {
  const username = "Handoff" + index;
  let proxy = await serveProxy(fixture.file);
  let client;
  let hold;
  try {
    client = connect(username, "hub.test", proxyPort, true);
    await waitFor(client, "Connected to hub");
    const player = client.uuid;
    await consoleCommand(fixture.servers.hub, `item replace entity ${username} hotbar.0 with minecraft:diamond 7`);
    await consoleCommand(fixture.servers.hub, `experience set ${username} 13 levels`);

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

    const record = JSON.parse(fs.readFileSync(path.join(fixture.journal, player + ".json"), "utf8"));
    assert.equal(record.active.server, step.expected);
    assert.equal(record.pending?.server, step.expected === "hub" ? "survival" : undefined);
    assert.match((record.pending ?? record.active).trace_id, /^[a-f0-9-]{36}$/);
    if (step.kill) {
      const server = fixture.servers[step.kill];
      const before = (await status(server)).boot;
      await crash(server.child);
      await crash(proxy);
      hold?.close?.();
      start(server);
      await ready(server, before);
    } else {
      await crash(proxy);
      hold?.close?.();
    }
    client.end();
    proxy = await serveProxy(fixture.file);
    const reconnectHost = step.expected === "hub" ? "survival.test" : "hub.test";
    client = connect(username, reconnectHost, proxyPort, true);
    await waitFor(client, "Connected to " + step.expected);
    await verifyOwner(fixture, player, step.expected);
    console.log(step.name + " recovered to " + step.expected + " with exact inventory and zero reservations");
    client.end();
    await waitForState("ordinary disconnect cleanup", async () => {
      const health = await status(fixture.servers[step.expected]);
      return !health.online.includes(player) &&
        !fs.existsSync(path.join(fixture.journal, player + ".json"));
    });
  } finally {
    hold?.close?.();
    client?.end();
    await crash(proxy);
  }
}

async function run() {
  const steps = [
    { name: "Proxy killed after reservation", server: "survival", route: "/reserve", expected: "hub" },
    { name: "Proxy killed after destination preparation", server: "survival", route: "/commit", expected: "hub" },
    { name: "Proxy killed after source release", server: "hub", route: "/release", expected: "hub" },
    { name: "Proxy killed after ownership commit", expected: "survival" },
    { name: "Proxy killed after destination activation", expected: "survival", accepted: true },
    { name: "Source and proxy killed after destination preparation", server: "survival", route: "/commit", expected: "hub", kill: "hub" },
    { name: "Destination and proxy killed after ownership commit", expected: "survival", kill: "survival" },
  ];
  const fixture = createFixture();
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
    for (let index = 0; index < steps.length; index++) {
      await scenario(fixture, relays, steps[index], index);
      await delay(200);
    }
  } finally {
    for (const server of Object.values(fixture.servers)) {
      if (server.child) await stop(server);
    }
    for (const service of Object.values(relays)) service.close();
  }
}

run().catch((error) => { console.error(error); process.exitCode = 1; });
