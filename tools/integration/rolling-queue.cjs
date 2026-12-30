const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { command, connect, waitFor } = require("./client.cjs");
const { clustered } = require("./recovery/cluster.cjs");
const { adminPort, crash, createFixture, host, ready, start, status, stop,
  waitForState } = require("./recovery/fixture.cjs");

function configure() {
  const fixture = createFixture();
  const { survival } = fixture.servers;
  fixture.env.HARNESS_TEST_MANAGED_GATE = "1";
  let config = fs.readFileSync(fixture.file, "utf8");
  for (const server of Object.values(fixture.servers)) {
    config = config.replace(`control = "${host}:${server.relay}"`,
      `control = "${host}:${server.port + 10}"`);
  }
  config += [
    "",
    "[servers.survival.on_demand]",
    `executable = ${JSON.stringify(process.execPath)}`,
    `arguments = ${JSON.stringify([path.join(__dirname, "recovery", "managed-launch.cjs"),
      survival.id, survival.launcher])}`,
    `directory = ${JSON.stringify(survival.dir)}`,
    "idle_seconds = 0",
  ].join("\n");
  fs.writeFileSync(fixture.file, config);
  const properties = path.join(survival.dir, "server.properties");
  fs.writeFileSync(properties, fs.readFileSync(properties, "utf8").replace("max-players=8", "max-players=1"));
  return fixture;
}

function reconnect(name, port) {
  const client = connect(name, "hub.test", port, true, { checkTimeoutInterval: 60000 });
  const write = client.write.bind(client);
  client.write = (packet, fields) => write(packet,
    packet === "set_protocol" ? { ...fields, nextState: 3 } : fields);
  return client;
}

async function exercise(cluster, survival, clients, primary) {
  const [first, second] = clients;
  await command(first, "server survival", "survival is starting");
  await command(second, "server survival", "Position 2");
  const standing = clients.map((client) => cluster.queued(client.uuid));
  assert.ok(standing[0].sequence < standing[1].sequence);

  const moves = Promise.all(clients.map((client) => cluster.moved(client)));
  await cluster.drain(adminPort);
  await moves;
  for (const client of clients) client.end();

  const follower = reconnect("QueueFollower", cluster.gatewayPort);
  clients.push(follower);
  await Promise.all([waitFor(follower, "Connected to hub"), waitFor(follower, "Position 2")]);
  const leader = reconnect("QueueLeader", cluster.gatewayPort);
  clients.push(leader);
  await Promise.all([waitFor(leader, "Connected to hub"), waitFor(leader, "Position 1")]);
  for (const [index, client] of [leader, follower].entries()) {
    assert.equal(cluster.lease(client.uuid)?.id?.proxy, cluster.nodes.second);
    const resumed = cluster.queued(client.uuid);
    assert.equal(resumed.ticket, standing[index].ticket);
    assert.equal(resumed.sequence, standing[index].sequence);
  }
  await crash(primary);
  const headAdmitted = waitFor(leader, "Connected to survival", 120000);
  fs.writeFileSync(path.join(survival.dir, "fixture-start"), "start\n");
  await headAdmitted;
  assert.deepEqual((await status(survival)).online, [leader.uuid]);
  assert.equal(cluster.queued(leader.uuid), undefined);

  await Promise.all([
    waitFor(follower, "Connected to survival", 30000),
    command(leader, "server hub", "Connected to hub"),
  ]);
  const current = await status(survival);
  assert.deepEqual(current.online, [follower.uuid]);
  assert.equal(current.reserved, 0);
  assert.equal(cluster.queued(follower.uuid), undefined);
  console.log("Both queue tickets kept FIFO order through the gateway drain and reverse-order reconnect");
}

async function main() {
  const fixture = configure();
  const { hub, survival } = fixture.servers;
  const cluster = clustered(fixture, true);
  const clients = [];
  let primary;
  try {
    start(hub);
    await ready(hub);
    await cluster.start();
    primary = await cluster.openSource();
    clients.push(...["QueueLeader", "QueueFollower"].map((name) => connect(name, "hub.test",
      cluster.gatewayPort, true, { checkTimeoutInterval: 60000 })));
    await Promise.all(clients.map((client) => waitFor(client, "Connected to hub")));
    await exercise(cluster, survival, clients, primary);
  } finally {
    for (const client of clients) client.end();
    if (primary) await crash(primary);
    await cluster.stop();
    fs.writeFileSync(path.join(survival.dir, "fixture-stop"), "stop\n");
    if (fs.existsSync(path.join(survival.dir, "fixture-launches"))) {
      await waitForState("managed Loom exit", () => fs.existsSync(path.join(survival.dir,
        "fixture-exit")), 50000);
    }
    if (hub.child) await stop(hub);
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
