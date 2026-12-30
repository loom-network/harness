const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { command, connect, waitFor } = require("./client.cjs");
const { idleSeconds, verifyRetirement } = require("./recovery/managed-retirement.cjs");
const { adminPort, crash, createFixture, host, proxyPort, serveProxy, start, status,
  stop, waitForState } = require("./recovery/fixture.cjs");

async function main() {
  const fixture = createFixture();
  const { hub, survival } = fixture.servers;
  const secondPort = 25636;
  const marker = path.join(survival.dir, "fixture-launches");
  const cleanup = path.join(survival.dir, "fixture-stop");
  const recover = process.env.HARNESS_TEST_MANAGED_RECOVERY === "1";
  const testRetirement = recover || process.env.HARNESS_TEST_MANAGED_RETIRE === "1";
  const env = { ...fixture.env, ...(recover ? { HARNESS_TEST_MANAGED_GATE: "1" } : {}) };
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
    `directory = ${JSON.stringify(path.relative(path.dirname(fixture.file), survival.dir))}`,
    ...(testRetirement ? [`idle_seconds = ${idleSeconds}`] : []),
    "[groups]",
    'games = ["survival"]',
  ].join("\n");
  fs.writeFileSync(fixture.file, config);
  const second = path.join(fixture.root, "second.toml");
  fs.writeFileSync(second, config.replace(`${host}:${proxyPort}`, `${host}:${secondPort}`)
    .replace(`admin_listen = "${host}:${adminPort}"`, ""));

  const proxies = [];
  const clients = [];
  async function startProxies() {
    for (const file of [fixture.file, second]) {
      const proxy = await serveProxy(file, env);
      proxies.push(proxy);
      proxy.stderr.pipe(process.stderr, { end: false });
    }
  }

  try {
    start(hub);
    await waitForState("hub ready", async () => (await status(hub).catch(() => undefined))?.ready, 120000);
    await startProxies();
    // The packet client times out on keep-alive gaps, including during rapid
    // switches when the next Loom server starts a fresh keep-alive interval.
    clients.push(connect("ManagedDemand", "hub.test", proxyPort, false, { checkTimeoutInterval: 60000 }));
    await waitFor(clients[0], "Connected to hub");

    // The cold world is a valid command destination on the source proxy.
    clients.push(connect("ManagedColdLogin", "survival.test", secondPort));
    const loginRejected = once(clients[1], "disconnect", { signal: AbortSignal.timeout(10000) });
    const [packet] = await Promise.all([
      loginRejected.then(([reply]) => reply),
      command(clients[0], "server games", "games is starting"),
      recover ? undefined : waitFor(clients[0], "Connected to survival", 120000),
    ]);
    assert.match(JSON.stringify(packet), /Your server is starting/);
    if (recover) {
      const record = path.join(survival.dir, ".harness-instance.json");
      const before = fs.readFileSync(record, "utf8");
      assert.equal(JSON.parse(before).boot, null);
      await Promise.all(proxies.splice(0).map(crash));
      await startProxies();
      const probe = connect("ManagedRecovery", "survival.test", secondPort);
      clients.push(probe);
      const [waiting] = await once(probe, "disconnect", { signal: AbortSignal.timeout(10000) });
      assert.match(JSON.stringify(waiting), /Your server is starting/);
      assert.equal(fs.readFileSync(record, "utf8"), before);
      assert.ok(!fs.existsSync(marker));
      fs.writeFileSync(path.join(survival.dir, "fixture-start"), "start\n");
    }
    await waitForState("managed launch record", () => fs.existsSync(marker));
    await waitForState("survival ready", async () => (await status(survival).catch(() => undefined))?.ready,
      120000);
    assert.match(fs.readFileSync(marker, "utf8"), /^\d+\r?\n$/);
    let player = clients[0];
    if (recover) {
      player = connect("ManagedAdopted", "survival.test", proxyPort, false, { checkTimeoutInterval: 60000 });
      clients.push(player);
      await waitFor(player, "Connected to survival");
    }
    const health = await status(survival);
    assert.deepEqual(health.online, [player.uuid]);
    assert.equal(health.reserved, 0);
    assert.equal((await status(hub)).players, 0);
    console.log("Cold routes started one Loom instance across two proxies and admitted only after readiness");
    if (testRetirement) await verifyRetirement(player, survival, health);
    if (recover) console.log("Proxy replacement adopted the original JVM launch across the startup gap");
  } finally {
    for (const client of clients) client.end();
    await Promise.all(proxies.map(crash));
    fs.writeFileSync(cleanup, "stop\n");
    await Promise.all([
      stop(hub),
      fs.existsSync(marker) && waitForState("managed exit", () => fs.existsSync(path.join(survival.dir,
        "fixture-exit")), 50000),
    ]);
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
