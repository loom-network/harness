const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { randomBytes } = require("node:crypto");
const { stripVTControlCharacters } = require("node:util");
const { backendFixture } = require("./backend-fixtures.cjs");
const { command, connect, waitFor } = require("./client.cjs");
const { adminPort, consoleCommand, crash, host, proxyPort, ready, serveProxy, start,
  status, stop } = require("./recovery/fixture.cjs");

async function verifyOwner(servers, player, owner) {
  for (const server of Object.values(servers)) {
    const health = await status(server);
    assert.equal(health.online.includes(player), owner === server.id, server.id);
    assert.equal(health.reserved, 0, server.id);
  }
}

async function rejectWrongForwardingSecret(fixture) {
  const port = 25636;
  const config = fs.readFileSync(fixture.file, "utf8")
    .replace(`${host}:${proxyPort}`, `${host}:${port}`)
    .replace(`admin_listen = "${host}:${adminPort}"`, "")
    .replace(fixture.servers.paper.forwardingSecret, randomBytes(32).toString("hex"));
  const file = path.join(fixture.root, "wrong-forwarding.toml");
  fs.writeFileSync(file, config);
  const proxy = await serveProxy(file, fixture.env);
  const client = connect("AdapterRejected", "paper.test", port, true);
  try {
    const [packet] = await once(client, "disconnect", { signal: AbortSignal.timeout(15000) });
    assert.match(packet.reason, /Login failed/);
    assert.equal((await status(fixture.servers.paper)).reserved, 0);
  } finally {
    client.end();
    await crash(proxy);
  }
}

async function exercise(fixture, client) {
  const { servers } = fixture;
  for (const id of ["fabric", "paper"]) {
    const health = await status(servers[id]);
    assert.equal(health.adapter, id);
    assert.ok(health.capabilities.includes("tickets"));
    assert.ok(health.capabilities.includes("permissions"));
    assert.ok(!health.capabilities.includes("regions"));
    assert.ok(health.p95 > 0, "Expected measured tick latency for " + id);
    assert.equal(health.capabilities.includes("velocity_forwarding"), id === "paper");
  }
  await waitFor(client, "Connected to hub");
  await command(client, "server paper", "Connected to paper");
  await verifyOwner(servers, client.uuid, "paper");
  await consoleCommand(servers.paper, "op AdaptedPlayer");
  await consoleCommand(servers.paper, "item replace entity AdaptedPlayer hotbar.0 with minecraft:diamond 7");
  await command(client, "server fabric", "Connected to fabric");
  await verifyOwner(servers, client.uuid, "fabric");
  await command(client, "server paper", "Connected to paper");
  await verifyOwner(servers, client.uuid, "paper");
  await consoleCommand(servers.paper, "data get entity AdaptedPlayer Inventory");
  const inventory = stripVTControlCharacters(fs.readFileSync(path.join(servers.paper.dir, "console.log"), "utf8"))
    .split(/\r?\n/).findLast((line) => line.includes("AdaptedPlayer has the following entity data"));
  assert.match(inventory ?? "", /minecraft:diamond/);
  assert.match(inventory ?? "", /\bcount:\s*7\b/);
  await rejectWrongForwardingSecret(fixture);
  console.log("Loom, Paper and standard Fabric switched with one owner and authenticated profiles");
}

async function main() {
  const fixture = backendFixture();
  const servers = Object.values(fixture.servers);
  let proxy;
  let client;
  try {
    servers.forEach(start);
    await Promise.all(servers.map((server) => ready(server)));
    proxy = await serveProxy(fixture.file, fixture.env);
    proxy.stderr.pipe(process.stderr, { end: false });
    client = connect("AdaptedPlayer", "hub.test", proxyPort, true, { checkTimeoutInterval: 60000 });
    await exercise(fixture, client);
  } finally {
    client?.end();
    if (proxy) await crash(proxy);
    await Promise.all(servers.filter((server) => server.child).map(stop));
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
