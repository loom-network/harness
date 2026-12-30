const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { command, connect, waitFor } = require("./client.cjs");
const { adminPort, crash, createFixture, host, proxyPort, serveProxy, start, status,
  stop, waitForState } = require("./recovery/fixture.cjs");

async function main() {
  const fixture = createFixture();
  const { hub, survival } = fixture.servers;
  const secondPort = 25636;
  const marker = path.join(survival.dir, "fixture-launches");
  const cleanup = path.join(survival.dir, "fixture-stop");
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
    "[groups]",
    'games = ["survival"]',
  ].join("\n");
  fs.writeFileSync(fixture.file, config);
  const second = path.join(fixture.root, "second.toml");
  fs.writeFileSync(second, config.replace(`${host}:${proxyPort}`, `${host}:${secondPort}`)
    .replace(`admin_listen = "${host}:${adminPort}"`, ""));

  const proxies = [];
  const clients = [];
  try {
    start(hub);
    await waitForState("hub ready", async () => (await status(hub).catch(() => undefined))?.ready, 120000);
    proxies.push(await serveProxy(fixture.file, fixture.env));
    proxies.push(await serveProxy(second, fixture.env));
    for (const proxy of proxies) proxy.stderr.pipe(process.stderr, { end: false });
    clients.push(connect("ManagedDemand", "hub.test", proxyPort));
    await waitFor(clients[0], "Connected to hub");

    // The cold world is a valid command destination on the source proxy.
    clients.push(connect("ManagedColdLogin", "survival.test", secondPort));
    const loginRejected = once(clients[1], "disconnect", { signal: AbortSignal.timeout(10000) });
    const [packet] = await Promise.all([
      loginRejected.then(([reply]) => reply),
      command(clients[0], "server games", "games is starting"),
    ]);
    assert.match(JSON.stringify(packet), /Your server is starting/);
    await waitForState("managed launch record", () => fs.existsSync(marker));
    await waitForState("survival ready", async () => (await status(survival).catch(() => undefined))?.ready,
      120000);
    assert.match(fs.readFileSync(marker, "utf8"), /^\d+\r?\n$/);
    await command(clients[0], "server games", "Connected to survival");
    const health = await status(survival);
    assert.deepEqual(health.online, [clients[0].uuid]);
    assert.equal(health.reserved, 0);
    assert.equal((await status(hub)).players, 0);
    console.log("Cold routes started one Loom instance across two proxies and admitted only after readiness");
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
