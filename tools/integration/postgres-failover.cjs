const assert = require("node:assert/strict");
const { randomBytes, randomUUID } = require("node:crypto");
const { once } = require("node:events");
const fs = require("node:fs");
const net = require("node:net");
const path = require("node:path");
const minecraft = require("../../../loom/tools/stress/build/node_modules/minecraft-protocol");
const { command, connect, waitFor } = require("./client.cjs");
const {
  adminPort, consoleCommand, crash, createFixture, host, proxyPort, ready, request,
  serveHarness, serveProxy, start, status, stop, waitForState,
} = require("./recovery/fixture.cjs");

const publicPort = 25640;
const players = ["SiteQueueLeader", "SiteQueuePeer"];

function createSites(fixture, namespace) {
  let base = fs.readFileSync(fixture.file, "utf8");
  for (const server of Object.values(fixture.servers)) {
    base = base.replace(`control = "${host}:${server.relay}"`, `control = "${host}:${server.port + 10}"`);
  }
  return [[proxyPort, adminPort, 25633, 25637], [25634, 25636, 25638, 25639]].map(
    ([game, admin, coordinator, gateway], index) => {
      const id = randomUUID();
      const file = path.join(fixture.root, `site-${index + 1}.toml`);
      const local = base.replace(`listen = "${host}:${proxyPort}"`, `listen = "${host}:${game}"`)
        .replace(`admin_listen = "${host}:${adminPort}"`, `admin_listen = "${host}:${admin}"`);
      fs.writeFileSync(file, `${local}\n[cluster]\naddress = "${host}:${coordinator}"\n` +
        `postgres_namespace = "${namespace}"\nid = "${id}"\nreplacement = "${host}:${publicPort}"\n` +
        `[cluster.gateway]\nlisten = "${host}:${gateway}"\n` +
        `proxies = [{game = "${host}:${game}", admin = "${host}:${admin}"}]\n`);
      return { id, file, coordinator, gateway, processes: [] };
    });
}

async function boot(site, env) {
  const coordinator = await serveHarness([site.file, "coordinator", "--control-only"], "Coordinator listening", env);
  site.processes.push(coordinator);
  const proxy = await serveProxy(site.file, env);
  site.processes.push(proxy);
  proxy.stderr.pipe(process.stderr, { end: false });
  const gateway = await serveHarness([site.file, "gateway"], "Gateway listening", env);
  site.processes.push(gateway);
  await waitForState("site ready", () => ping(site.gateway));
}

async function ping(port) {
  const status = await minecraft.ping({ host, port, version: "1.21.1", closeTimeout: 1000, noPongTimeout: 350 })
    .catch(() => null);
  return status?.version?.protocol === 767;
}

async function publicListener(sites) {
  const sockets = new Set();
  function watch(socket) {
    sockets.add(socket);
    socket.on("error", () => socket.destroy());
    socket.once("close", () => sockets.delete(socket));
  }
  const listener = net.createServer(async client => {
    watch(client);
    for (const site of sites) {
      if (!await ping(site.gateway)) continue;
      if (client.destroyed) return;
      const proxy = net.createConnection(site.gateway, host);
      watch(proxy);
      if (!await once(proxy, "connect").then(() => true, () => false)) continue;
      if (client.destroyed) {
        proxy.destroy();
        return;
      }
      client.once("close", () => proxy.destroy());
      proxy.once("close", () => client.destroy());
      client.pipe(proxy).pipe(client);
      return;
    }
    client.destroy();
  });
  listener.listen(publicPort, host);
  await once(listener, "listening");
  return () => {
    for (const socket of sockets) socket.destroy();
    listener.close();
  };
}

async function call(site, env, body, admin = false) {
  const token = admin ? env.HARNESS_ADMIN_TOKEN : env.HARNESS_CLUSTER_TOKEN;
  const response = await fetch(`http://${host}:${site.coordinator}/${admin ? "admin" : "lease"}`, {
    method: "POST", headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" },
    body: JSON.stringify(body), signal: AbortSignal.timeout(5000),
  });
  assert.equal(response.status, 200);
  return response.json();
}

async function lease(site, env, player) {
  const { online } = await call(site, env, "List", true);
  return online.find(peer => peer.id.player === player);
}

async function setDrain(server, action) {
  const { boot } = await status(server);
  const result = await request(server, action, JSON.stringify({ boot }));
  assert.equal(await result.json(), "ok");
}

function login(name, port = publicPort) {
  return connect(name, "hub.test", port, true, { checkTimeoutInterval: 60000 });
}

async function competingClaims(sites, env) {
  const player = randomUUID();
  const claims = sites.map(site => ({ player, proxy: site.id, session: randomUUID() }));
  const results = await Promise.all(sites.map((site, index) =>
    call(site, env, { Claim: { id: claims[index], name: "CompetingClaim" } })));
  assert.deepEqual(results.map(result => result.denied).sort(), ["Duplicate session", null]);
  const winner = results.findIndex(result => result.denied === null);
  await call(sites[1 - winner], env, { Release: { id: claims[winner] } });
}

async function recoverPlayers(sites, env, fixture, clients) {
  const [first, remaining] = sites;
  const { hub, survival } = fixture.servers;
  await setDrain(survival, "/drain");
  clients.push(...players.map(name => login(name)));
  await Promise.all(clients.map(client => waitFor(client, "Connected to hub")));
  const [leader, follower] = clients;
  await consoleCommand(hub, `item replace entity ${follower.username} hotbar.0 with minecraft:diamond 7`);
  const standing = [];
  for (const client of clients) {
    const current = await lease(remaining, env, client.uuid);
    assert.equal(current.id.proxy, first.id);
    const { waiting } = await call(remaining, env, { Queue: { id: current.id,
      change: { Enter: { route: "survival", source: "hub", timeout_seconds: 120 } } } });
    assert.equal(waiting.position, standing.length + 1);
    standing.push(waiting.ticket);
  }

  await Promise.all(first.processes.map(crash));
  await waitForState("old site lease expiry", async () =>
    !(await lease(remaining, env, leader.uuid)) && !(await lease(remaining, env, follower.uuid)), 30000);
  const followers = [];
  for (const [index, player] of [follower, leader].entries()) {
    const client = login(player.username);
    clients.push(client);
    followers.push(client);
    const inventory = once(client, "window_items", { signal: AbortSignal.timeout(12000) });
    await Promise.all([waitFor(client, "Connected to hub"), waitFor(client, `Position ${2 - index}`)]);
    const [snapshot] = await inventory;
    if (index === 0) {
      const data = require("../../../loom/tools/stress/build/node_modules/minecraft-data")("1.21.1");
      assert.equal(snapshot.items[36].itemId, data.itemsByName.diamond.id);
      assert.equal(snapshot.items[36].itemCount, 7);
    }
    const current = await lease(remaining, env, client.uuid);
    assert.equal(current.id.proxy, remaining.id);
    const result = await call(remaining, env, { Heartbeat: { id: current.id, server: "hub" } });
    assert.equal(result.waiting.ticket, standing[1 - index]);
    assert.equal(result.waiting.position, 2 - index);
  }
  assert.equal((await status(hub)).players, 2);
  assert.equal((await status(survival)).reserved, 0);

  const [newFollower, newLeader] = followers;
  const admitted = waitFor(newLeader, "Connected to survival");
  await setDrain(survival, "/reopen");
  await admitted;
  assert.deepEqual((await status(survival)).online, [newLeader.uuid]);
  await Promise.all([waitFor(newFollower, "Connected to survival"), command(newLeader, "server hub", "Connected to hub")]);
  assert.deepEqual((await status(survival)).online, [newFollower.uuid]);
}

async function run() {
  const url = process.env.HARNESS_TEST_COORDINATOR_DATABASE_URL;
  assert.ok(url, "Set HARNESS_TEST_COORDINATOR_DATABASE_URL to a disposable PostgreSQL database");
  const fixture = createFixture();
  const namespace = "failover-" + randomUUID();
  const env = { ...fixture.env, HARNESS_CLUSTER_TOKEN: randomBytes(32).toString("hex"),
    HARNESS_COORDINATOR_DATABASE_URL: url };
  const sites = createSites(fixture, namespace);
  const servers = Object.values(fixture.servers);
  const survival = path.join(fixture.servers.survival.dir, "server.properties");
  fs.writeFileSync(survival, fs.readFileSync(survival, "utf8").replace("max-players=8", "max-players=1"));
  const clients = [];
  let close;
  try {
    for (const server of servers) start(server);
    await Promise.all(servers.map(server => ready(server)));
    await Promise.all(sites.map(site => boot(site, env)));
    await competingClaims(sites, env);
    close = await publicListener(sites);
    await recoverPlayers(sites, env, fixture, clients);
    console.log("Both coordinator replicas agreed on ownership; a site loss preserved the public address, FIFO tickets, and inventory");
  } finally {
    for (const client of clients) client.end();
    close?.();
    await Promise.all(sites.flatMap(site => site.processes.map(crash)));
    await Promise.all(servers.filter(server => server.child).map(stop));
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
