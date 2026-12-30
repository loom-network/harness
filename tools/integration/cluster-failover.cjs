const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { spawnSync } = require("node:child_process");
const { connect, waitFor } = require("./client.cjs");
const { clustered } = require("./recovery/cluster.cjs");
const {
  consoleCommand, crash, createFixture, ready, serveHarness, serveProxy, start, status, stop,
  waitForState,
} = require("./recovery/fixture.cjs");

function waitForPromotion(child, banner) {
  let stderr = "";
  const collect = data => { stderr += data; };
  child.stderr.on("data", collect);
  return waitForState(banner, () => stderr.includes(banner), 8000)
    .finally(() => child.stderr.off("data", collect));
}

function doctor(file, env, checks) {
  const exe = env.HARNESS_TEST_EXE || "target/debug/harness.exe";
  const run = (config, variables) => spawnSync(exe, ["doctor", config], {
    env: variables, encoding: "utf8", timeout: 15000,
  });
  const accepted = run(file, env);
  assert.equal(accepted.status, 0, [accepted.stdout, accepted.stderr].join("\n"));
  assert.match(accepted.stdout, /OK coordinator/);
  assert.match(accepted.stdout, /authenticated forwarding true/);
  assert.match(accepted.stdout, /verified protocol status for 767, 779/);
  assert.match(accepted.stdout, /OK backend survival/);
  if (!checks) return;

  const invalid = path.join(path.dirname(file), "invalid-secret.toml");
  const different = "wrong-" + "s".repeat(40);
  const config = fs.readFileSync(file, "utf8").replace(/secret\s*=\s*"[^"]+"/u,
    `secret = "${different}"`);
  fs.writeFileSync(invalid, config);
  const rejected = run(invalid, env);
  assert.equal(rejected.status, 1, rejected.stderr);
  assert.match(rejected.stdout, /FAIL backend hub: Authenticated control health check failed/);
  assert.doesNotMatch(rejected.stdout + rejected.stderr, new RegExp(different));
  const badToken = run(file, { ...env, HARNESS_CLUSTER_TOKEN: different });
  assert.equal(badToken.status, 1, badToken.stderr);
  assert.match(badToken.stdout, /FAIL coordinator/);
  assert.doesNotMatch(badToken.stdout + badToken.stderr, new RegExp(different));
}

async function failover(fixture, cluster, processes) {
  const first = path.join(fixture.root, "first.toml");
  const second = path.join(fixture.root, "second.toml");
  async function service(args, banner) {
    const child = await serveHarness([first, ...args], banner, cluster.env);
    processes.push(child);
    return child;
  }
  const coordinator = await service(["coordinator", "--control-only"], "Coordinator listening");
  const standby = await service(["coordinator", "--control-only", "--standby"], "Coordinator standby");
  const gateway = await service(["gateway"], "Gateway listening");
  const gatewayStandby = await service(["gateway", "--standby"], "Standby waiting");
  processes.push(await cluster.openSource(), await serveProxy(second, cluster.env));
  let client;
  const player = "FailoverPlayer";
  try {
    client = connect(player, "survival.test", cluster.gatewayPort, true, { checkTimeoutInterval: 60000 });
    await waitFor(client, "Connected to survival");
    const id = client.uuid;
    const initial = cluster.lease(id);
    await consoleCommand(fixture.servers.survival, `item replace entity ${player} hotbar.0 with minecraft:diamond 7`);
    await Promise.all([waitForPromotion(standby, "Coordinator listening"), crash(coordinator)]);
    await waitForState("renewed player lease", () => cluster.lease(id)?.expires > initial.expires);
    assert.deepEqual(cluster.lease(id).id, initial.id);
    const duplicate = connect(player, "hub.test", cluster.gatewayPort, true);
    try {
      const [rejected] = await once(duplicate, "disconnect", { signal: AbortSignal.timeout(8000) });
      assert.match(JSON.stringify(rejected), /already connected/i);
    } finally {
      duplicate.end();
    }
    doctor(first, cluster.env, true);

    let disconnected = false;
    client.once("end", () => { disconnected = true; });
    await Promise.all([
      waitForPromotion(gatewayStandby, "Gateway listening"),
      waitForState("gateway client closed", () => disconnected, 8000),
      crash(gateway),
    ]);
    await waitForState("released player lease", () => !cluster.lease(id));
    client = connect(player, "hub.test", cluster.gatewayPort, true, { checkTimeoutInterval: 60000 });
    const inventory = once(client, "window_items", { signal: AbortSignal.timeout(10000) });
    await waitFor(client, "Connected to survival");
    const [snapshot] = await inventory;
    const items = require("../../../loom/tools/stress/build/node_modules/minecraft-data")("1.21.1").itemsByName;
    assert.equal(snapshot.items[36].itemId, items.diamond.id);
    assert.equal(snapshot.items[36].itemCount, 7);
    assert.deepEqual((await status(fixture.servers.survival)).online, [id]);
    assert.equal((await status(fixture.servers.hub)).players, 0);
    doctor(first, cluster.env, false);
    console.log("Coordinator failover kept the active session; gateway failover restored its server and inventory");
  } finally {
    client?.end();
  }
}

async function run() {
  const fixture = createFixture();
  let config = fs.readFileSync(fixture.file, "utf8");
  const servers = Object.values(fixture.servers);
  for (const server of servers) {
    config = config.replace(`control = "127.0.0.1:${server.relay}"`,
      `control = "127.0.0.1:${server.port + 10}"`);
  }
  fs.writeFileSync(fixture.file, "experimental_protocols = [779]\n" + config);
  const cluster = clustered(fixture, true);
  const processes = [];
  try {
    for (const server of servers) start(server);
    await Promise.all(servers.map(server => ready(server)));
    await failover(fixture, cluster, processes);
  } finally {
    await Promise.all(processes.map(crash));
    await Promise.all(servers.filter(server => server.child).map(stop));
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
