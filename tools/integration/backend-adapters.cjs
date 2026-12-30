const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { spawnSync } = require("node:child_process");
const { randomBytes } = require("node:crypto");
const { stripVTControlCharacters } = require("node:util");
const { backendFixture } = require("./backend-fixtures.cjs");
const { command, connect, waitFor } = require("./client.cjs");
const { clustered } = require("./recovery/cluster.cjs");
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
    const checks = doctor(fixture, file);
    assert.equal(checks.status, 1, checks.stderr);
    assert.match(checks.stdout, /FAIL backend paper: Paper did not acknowledge the forwarding proof/);
    const [packet] = await once(client, "disconnect", { signal: AbortSignal.timeout(15000) });
    assert.match(packet.reason, /Login failed/);
    assert.equal((await status(fixture.servers.paper)).reserved, 0);
  } finally {
    client.end();
    await crash(proxy);
  }
}

function doctor(fixture, file) {
  const exe = fixture.env.HARNESS_TEST_EXE || "target/debug/harness.exe";
  return spawnSync(exe, ["doctor", file], { env: fixture.env, encoding: "utf8", timeout: 15000 });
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
  const checks = doctor(fixture, fixture.file);
  assert.equal(checks.status, 0, checks.stdout + checks.stderr);
  assert.match(checks.stdout, /OK backend paper:.*verified Velocity forwarding and admission rejection/);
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

async function verifyGatewayAddress(fixture) {
  const cluster = clustered(fixture, true, "::1");
  let proxy;
  let client;
  try {
    await cluster.start();
    proxy = await cluster.openSource();
    client = connect("ForwardedPlayer", "paper.test", cluster.gatewayPort, true, { host: "::1" });
    await waitFor(client, "Connected to paper");
    await verifyOwner(fixture.servers, client.uuid, "paper");
    const log = fs.readFileSync(path.join(fixture.servers.paper.dir, "console.log"), "utf8");
    assert.match(log, /ForwardedPlayer\[\/\[?(?:::1|0:0:0:0:0:0:0:1)\]?:\d+\] logged in/);
    console.log("Paper received the player's IPv6 address through the IPv4 proxy listeners");
  } finally {
    client?.end();
    if (proxy) await crash(proxy);
    await cluster.stop();
  }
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
    client.end();
    client = undefined;
    await crash(proxy);
    proxy = undefined;
    await verifyGatewayAddress(fixture);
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
