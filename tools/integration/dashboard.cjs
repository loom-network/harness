const assert = require("node:assert/strict");
const { execFileSync, spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");
const { connect, command, waitFor, delay } = require("./client.cjs");
const { operator } = require("./operator.cjs");
const maintenance = require('./dashboard-maintenance.cjs');
const managed = require('./dashboard-restart.cjs');
const stats = require('./dashboard-statistics.cjs');

const root = fs.mkdtempSync("build/dashboard-");
const directory = path.join(root, "addons/dashboard");
const base = "http://127.0.0.1:25656";
const binary = process.env.HARNESS_TEST_EXE || "target/debug/harness.exe";
const file = path.join(root, "harness.toml");
let cookie = "";
let proxy;
let delayPermissions = false;
let lowTps = false;
let managedServer;
const control = http.createServer((req, res) => {
  if (delayPermissions && req.url === "/permissions") {
    req.resume();
    res.writeHead(503).end();
    return;
  }
  const backend = http.request({ host: "127.0.0.1", port: 25611, path: req.url, method: req.method, headers: req.headers }, response => {
    if (maintenance.intercept(req, res, response)) return;
    if (lowTps && req.url === "/health" && response.statusCode === 200) {
      const buffers = [];
      response.on("data", (data) => buffers.push(data));
      response.on("end", () => {
        const health = JSON.parse(Buffer.concat(buffers));
        const body = JSON.stringify({ ...health, tps: 14 });
        res.writeHead(200, { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(body) });
        res.end(body);
      });
      return;
    }
    res.writeHead(response.statusCode, response.headers);
    response.pipe(res);
  });
  backend.on("error", () => res.writeHead(503).end());
  req.pipe(backend);
});

function prepare() {
  fs.mkdirSync(directory, { recursive: true });
  fs.cpSync("extensions/dashboard", directory, {
    recursive: true,
    filter: (file) => !["node_modules", "dist", ".tanstack"].includes(path.basename(file)),
  });
  if (process.env.DASHBOARD_WEB) {
    fs.cpSync(process.env.DASHBOARD_WEB, path.join(directory, "web"), {
      recursive: true, filter: (file) => !["node_modules", "dist", ".tanstack"].includes(path.basename(file)),
    });
  }
  fs.symlinkSync(path.resolve("extensions/dashboard/web/node_modules"),
    path.join(directory, "web/node_modules"), process.platform === "win32" ? "junction" : "dir");
  for (const name of ["quests", "economy"]) {
    fs.cpSync("extensions/" + name, path.join(root, "addons", name), { recursive: true });
  }
  fs.copyFileSync("extensions/social/build/libs/harness-social-1.0.0.jar", path.join(root, "addons/social.jar"));
  fs.mkdirSync(path.join(root, "addons/probe"));
  fs.writeFileSync(path.join(root, "addons/probe/index.js"),
    `import {command} from "harness";
    command("restricted").requires("probe.restricted").executes(() => 1);
    command("brokenroute").executes((event, ui) => ui.route("missing"));
    command("slow").executes(() => { while (true) {} });
    export default {capabilities: ["events", "routing", "ui"]};`);
  const config = fs.readFileSync("build/fixture.toml", "utf8").replace("25600", "25655").replace("25611", "25657")
    .replace('maintenance = "hub"', 'maintenance = "survival"\ndefault_route = "entry"')
    .replace('[hosts]', '[ordered_routes]\nentry = ["hub", "survival"]\n[hosts]')
    .replace("placement = true", "placement = false");
  const dashboard = config + '\n[web.apps.dashboard]\nport = 25656\nnetwork = true\npreview = true\n';
  const fixture = managed.configure(dashboard, root);
  managedServer = fixture.server;
  fs.writeFileSync(file, fixture.config);
}

async function start() {
  proxy = spawn(binary, [file],
    { stdio: ["pipe", "inherit", "pipe"] });
  let output = "";
  proxy.stderr.on("data", (data) => {
    output += data;
    process.stderr.write(data);
  });
  const deadline = Date.now() + 90000;
  while (!output.includes("Harness listening")) {
    assert.equal(proxy.exitCode, null, "Proxy exited");
    assert.ok(Date.now() < deadline, "Dashboard startup timeout");
    await delay(100);
  }
  await delay(1200);
}

async function stop() {
  if (proxy?.exitCode === null) {
    proxy.stdin.end("stop\n");
    await once(proxy, "exit", { signal: AbortSignal.timeout(15000) });
  }
}

async function call(route, body, status = 200, origin = base) {
  const headers = { origin, cookie, "Content-Type": "application/json" };
  const result = await fetch(base + "/api/" + route, {
    method: body === undefined ? "GET" : "POST",
    headers, body: JSON.stringify(body), signal: AbortSignal.timeout(90000),
  }).catch((error) => { throw new Error(route + " request failed", { cause: error }); });
  const data = await result.json();
  assert.equal(result.status, status, route + ": " + JSON.stringify(data));
  if (result.headers.has("set-cookie")) {
    const value = result.headers.get("set-cookie");
    assert.match(value, /HttpOnly; SameSite=Strict/);
    cookie = value.split(";")[0];
  }
  return data;
}

async function waitForIncident(predicate) {
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    const incident = (await call("incidents")).find(predicate);
    if (incident) return incident;
    await delay(1000);
  }
  assert.fail("Missing incident: " + predicate);
}

async function alerts(client, username) {
  await command(client, "brokenroute", "connect to");
  const failure = await waitForIncident((row) => row.kind === "transfer" && row.player === username);
  assert.ok(failure.traceId, "The transfer incident is missing its trace ID");
  const trace = await call("routing/" + failure.traceId);
  assert.equal(trace.success, false);
  assert.equal(trace.protocol, 767);
  assert.ok(trace.stages.length > 0);
  assert.ok((await call("routing")).some((row) => row.traceId === failure.traceId));
  await call("routing/00000000-0000-4000-8000-000000000001", undefined, 404);
  await command(client, "slow", "temporarily unavailable");
  await waitForIncident((row) => row.kind === "addon" && row.detail.includes("probe") && row.detail.includes("1 timeout"));
  lowTps = true;
  const incident = await waitForIncident((row) => row.kind === "tps" && row.server === "hub");
  assert.ok(incident.player.includes(username));
  lowTps = false;
  await waitForIncident((row) => row.id === incident.id && row.resolvedAt);
  console.log("Routing trace, transfer failure, V8 timeout, TPS loss and recovery passed");
}

function reopenFixture() {
  execFileSync(binary, ["build/fixture.toml", "reopen", "hub"], { timeout: 10000 });
}

async function run() {
  prepare();
  reopenFixture();
  control.listen(25657, "127.0.0.1");
  await once(control, "listening");
  let client;
  try {
    await start();
    assert.match(await (await fetch(base + "/players", { headers: { accept: "text/html" } })).text(), /Harness/);
    assert.equal(await call("session"), null);
    assert.equal((await call("preview")).players.length, 0);
    await call("snapshot", undefined, 401);
    await call("routing", undefined, 401);
    await call("statistics/1h", undefined, 401);
    await call("device", {}, 403, "http://localhost:9999");
    const device = await call("device", {});
    assert.equal(await call("poll", { secret: device.secret }), null);
    const username = "Panel" + Date.now().toString().slice(-9);
    client = connect(username, "hub.test", 25655, false, { checkTimeoutInterval: 120000 });
    await waitFor(client, "Connected to hub");
    const approve = "dashboard approve " + device.code;
    await command(client, approve, "need dashboard access");
    await command(client, "restricted", "permission");
    await operator(client, "hub", true);
    await command(client, approve, "Browser approved");
    const viewer = await call("poll", { secret: device.secret });
    assert.equal(viewer.manage, true);
    assert.equal(viewer.id, client.uuid);
    assert.equal(viewer.name, username);
    await call("poll", { secret: device.secret }, 410);
    assert.equal((await call("session")).id, viewer.id);
    const snapshot = await call("snapshot");
    assert.ok(snapshot.players.some((p) => p.id === viewer.id));
    assert.ok(snapshot.servers.some((s) => s.id === "hub" && s.ready));
    assert.ok(snapshot.addons.some((a) => a.name === "dashboard"));
    assert.ok((await call("history/" + viewer.id)).length > 0);
    assert.equal((await call("preview")).players.length, 0);
    delayPermissions = true;
    await call("snapshot", undefined, 503);
    await call("action", { type: "proxy-drain" }, 503);
    delayPermissions = false;
    assert.equal((await call("session")).id, viewer.id);
    assert.equal((await call("snapshot")).draining, false);
    console.log("Temporary permission failure preserved session and blocked actions");
    const inspection = await call("inspect/" + viewer.id);
    assert.equal(inspection.operator, true);
    assert.ok(inspection.denials.some((row) => row.permission === "probe.restricted"));
    assert.ok((await call("players")).some((row) => row.name === username && row.online));
    const regions = await call("regions/hub");
    assert.ok(regions.regions.some((region) => region.chunks.some((chunk) => chunk.players)));
    assert.ok(regions.regions.every((region) => "workerMs" in region && "chunkCount" in region));
    const pages = await call("pages");
    assert.equal(pages.length, 3);
    for (const page of pages) {
      const table = await call("pages/" + page.addon + "/" + page.id);
      assert.ok(table.columns.length > 0);
    }
    await command(client, "reward", "100");
    assert.ok((await call("pages/economy/transactions")).rows.some((row) => row.includes(username)));
    const settings = (await call("addons")).find((a) => a.name === "economy");
    assert.ok(settings.commands.includes("reward"));
    const edit = { name: "economy", revision: settings.revision, changes: { daily: 250 }, apply: false };
    assert.equal((await call("settings", edit)).after.daily, 250);
    await call("settings", { ...edit, changes: { daily: "invalid" } }, 400);
    assert.equal((await call("addons")).find((a) => a.name === "economy").settings.daily, 100);
    const probe = path.join(root, "addons/probe/index.js");
    const source = fs.readFileSync(probe, "utf8");
    fs.writeFileSync(probe, "throw new Error('Broken reload');");
    await call("settings", { ...edit, apply: true }, 400);
    assert.equal(fs.existsSync(path.join(root, "addons/config/economy.json")), false);
    assert.equal((await call("addons")).find((a) => a.name === "economy").settings.daily, 100);
    fs.writeFileSync(probe, source);
    const applied = await call("settings", { ...edit, apply: true });
    await call("settings", edit, 409);
    await call("rollback", { name: "economy", revision: applied.revision });
    assert.equal((await call("addons")).find((a) => a.name === "economy").settings.daily, 100);
    assert.ok((await call("audit")).some((row) => row.action === "rollback" && row.success));
    console.log("Inspector, regions, page providers, settings and audit passed");
    await alerts(client, username);
    const recorded = await stats.beforeRestart(call);
    await call("action", { type: "proxy-drain" });
    assert.equal((await call("snapshot")).draining, true);
    await call("action", { type: "proxy-reopen" });
    await operator(client, "hub", false);
    await call("snapshot", undefined, 403);
    await call("action", { type: "proxy-drain" }, 403);
    await operator(client, "hub", true);
    console.log("Device approval, live data and immediate permission changes passed");
    const other = await call("device", {});
    await command(client, "dashboard approve " + other.code, "Browser approved");
    const first = cookie;
    cookie = "";
    await call("poll", { secret: other.secret });
    const second = cookie;
    cookie = first;
    const sessions = await call("sessions");
    assert.equal(sessions.length, 2);
    await call("revoke", { id: sessions.find((s) => !s.current).id });
    cookie = second;
    await call("snapshot", undefined, 401);
    cookie = first;
    await maintenance.verify(call, viewer.id);
    await Promise.all([
      waitFor(client, "Connected to survival"),
      call("action", { type: "evacuate", server: "hub", target: "survival", limit: 1 }).then((batch) => {
        assert.equal(batch.queued, 1, JSON.stringify(batch));
      }),
    ]);
    await delay(750);
    await operator(client, "survival", true);
    await call("action", { type: "reopen", server: "hub" });
    await command(client, "hub", "Connected to hub");
    console.log("Session revocation and maintenance transfer passed");
    await managed.verify(call, managedServer);
    client.end();
    await delay(1100);
    assert.ok((await call("players")).some((row) => row.name === username && !row.online));
    await stop();
    await start();
    assert.equal((await call("session")).id, viewer.id);
    const offline = await call("inspect/" + viewer.id);
    assert.equal(offline.online, false);
    assert.equal(offline.operator, true);
    assert.ok(offline.transfers.some((row) => row.destination === "survival"));
    assert.ok(offline.denials.some((row) => row.permission === "probe.restricted"));
    assert.ok((await call("incidents")).some((row) => row.kind === "tps" && row.resolvedAt));
    await stats.afterRestart(call, recorded);
    console.log("Offline history, denials, incidents and statistics survived restart");
    const old = cookie;
    await call("logout", {});
    cookie = old;
    await call("snapshot", undefined, 401);
  } finally {
    control.close();
    client?.end();
    try {
      await Promise.all([stop(), managed.cleanup(managedServer)]);
    } finally {
      reopenFixture();
    }
  }
}

run().catch((error) => { console.error(error); process.exitCode = 1; });
