const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { command, connect, delay, waitFor } = require("./client.cjs");
const { clustered } = require("./recovery/cluster.cjs");
const { adminPort, consoleCommand, crash, createFixture, host, names, ready, start,
  status, stop, waitForState } = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");

function login(cluster, fromTransfer = false) {
  const client = connect("RollingPlayer", fromTransfer ? "hub.test" : "survival.test",
    cluster.gatewayPort, true, { checkTimeoutInterval: 60000 });
  if (fromTransfer) {
    const write = client.write.bind(client);
    client.write = (name, fields) => write(name,
      name === "set_protocol" ? { ...fields, nextState: 3 } : fields);
  }
  return client;
}

async function drain(cluster, port) {
  const result = await fetch(`http://${host}:${port}/proxy-drain`, {
    method: "POST",
    headers: { Authorization: "Bearer " + cluster.env.HARNESS_ADMIN_TOKEN },
    signal: AbortSignal.timeout(5000),
  });
  assert.equal(result.status, 200);
  assert.equal((await result.json()).draining, true);
}

async function moved(client, cluster) {
  const [packet] = await once(client, "transfer", { signal: AbortSignal.timeout(15000) });
  assert.equal(packet.host, host);
  assert.equal(packet.port, cluster.gatewayPort);
}

async function owner(fixture, cluster, player, proxy) {
  await waitForState("replacement ownership", () => cluster.lease(player)?.id?.proxy === proxy);
  for (const name of names) {
    const health = await status(fixture.servers[name]);
    assert.equal(health.online.includes(player), name === "survival");
    assert.equal(health.reserved, 0);
  }
  const file = path.join(fixture.state, "survival", player + ".nbt");
  const saved = nbt.simplify((await nbt.parse(fs.readFileSync(file))).parsed);
  assert.equal(saved.server, "survival");
  assert.equal(saved.data.items.find((item) => item.Slot === 0)?.id, "minecraft:diamond");
  assert.equal(saved.data.items.find((item) => item.Slot === 0)?.count, 7);
}

async function exercise(fixture, cluster) {
  let primary;
  let client;
  try {
    primary = await cluster.openSource();
    client = login(cluster);
    await waitFor(client, "Connected to survival");
    const player = client.uuid;
    assert.equal(cluster.lease(player)?.id?.proxy, cluster.nodes.first);
    await consoleCommand(fixture.servers.survival,
      "item replace entity RollingPlayer hotbar.0 with minecraft:diamond 7");

    const firstMove = moved(client, cluster);
    await drain(cluster, adminPort);
    await firstMove;
    client.end();
    client = login(cluster, true);
    await waitFor(client, "Connected to survival");
    await owner(fixture, cluster, player, cluster.nodes.second);

    await crash(primary);
    const secondMove = moved(client, cluster);
    await drain(cluster, cluster.replacementAdminPort);
    await delay(1300);
    await command(client, "server", "Available:");
    assert.equal(cluster.lease(player)?.id?.proxy, cluster.nodes.second);
    primary = await cluster.openSource();
    await secondMove;
    client.end();
    client = login(cluster, true);
    await waitFor(client, "Connected to survival");
    await owner(fixture, cluster, player, cluster.nodes.first);
    console.log("Both proxy drains used one address and preserved world ownership and inventory");
  } finally {
    client?.end();
    if (primary) await crash(primary);
  }
}

async function main() {
  const fixture = createFixture();
  const cluster = clustered(fixture, true);
  const servers = Object.values(fixture.servers);
  const relays = [];
  try {
    for (const server of servers) {
      relays.push(await relay(server));
      start(server);
    }
    await Promise.all(servers.map((server) => ready(server)));
    await cluster.start();
    await exercise(fixture, cluster);
  } finally {
    await cluster.stop();
    for (const control of relays) control.close();
    await Promise.all(servers.filter((server) => server.child).map(stop));
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
