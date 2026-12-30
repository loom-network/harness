const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { randomBytes, randomUUID } = require("node:crypto");
const { once } = require("node:events");
const { connect, plain, waitFor } = require("./client.cjs");
const { adminPort, crash, createFixture, host, proxyPort, ready, request, serveProxy,
  start, status, stop, waitForState } = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");

const reference = /Routing reference ([0-9a-f-]{36})/;

function traceMessage(client) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      client.off("system_chat", receive);
      reject(new Error("Missing routing reference"));
    }, 15000);
    function receive(packet) {
      const match = reference.exec(plain(packet.content));
      if (!match) return;
      clearTimeout(timer);
      client.off("system_chat", receive);
      resolve(match[1]);
    }
    client.on("system_chat", receive);
  });
}

function prepareConfig(fixture) {
  let config = fs.readFileSync(fixture.file, "utf8");
  config = config.replace('[hosts]\n', '[hosts]\n"rejected.test" = "choices"\n');
  config += '\n[groups]\nchoices = ["hub", "survival", "cold", "locked"]\n';
  for (const [index, id] of ["cold", "locked"].entries()) {
    config += `[servers.${id}]\naddress = "${host}:${25643 + index}"\ncontrol = "${host}:${25653 + index}"\n`;
    config += `secret = "${randomBytes(32).toString("hex")}"\n`;
    if (id === "locked") config += 'permission = "private.join"\n';
  }
  fs.writeFileSync(fixture.file, config);
  const properties = path.join(fixture.servers.hub.dir, "server.properties");
  fs.writeFileSync(properties, fs.readFileSync(properties, "utf8").replace("max-players=8", "max-players=1"));
}

function admin(fixture, endpoint, authenticated = true) {
  return fetch(`http://${host}:${adminPort}/${endpoint}`, {
    headers: authenticated ? { Authorization: "Bearer " + fixture.env.HARNESS_ADMIN_TOKEN } : {},
    signal: AbortSignal.timeout(5000),
  });
}

async function trace(fixture, id) {
  const result = await admin(fixture, "traces/" + id);
  assert.equal(result.status, 200);
  const record = await result.json();
  assert.equal(record.trace_id, id);
  assert.equal(record.success, false);
  return record;
}

function reasons(record) {
  return Object.fromEntries(record.candidates.map(({ server, eligibility }) => [server, eligibility]));
}

async function setDrain(fixture, action) {
  const survival = fixture.servers.survival;
  const boot = (await status(survival)).boot;
  const response = await request(survival, action, JSON.stringify({ boot }));
  assert.equal(await response.json(), "ok");
  const gauge = 'harness_backend_draining{server="survival"} ' + Number(action === "/drain");
  await waitForState(action + " sample", async () => (await (await admin(fixture, "metrics")).text()).includes(gauge));
}

async function runChecks(fixture, client, survivalRelay) {
  await waitFor(client, "Connected to hub");
  await setDrain(fixture, "/drain");

  const switchRef = traceMessage(client);
  client.write("chat_command", { command: "server choices" });
  const switchRecord = await trace(fixture, await switchRef);
  assert.equal(switchRecord.requested, "choices");
  assert.deepEqual(reasons(switchRecord), {
    hub: "current_server", survival: "draining", cold: "no_fresh_health", locked: "permission_denied",
  });

  const rejected = connect("TraceRejected", "rejected.test", proxyPort, true);
  try {
    const [packet] = await once(rejected, "disconnect", { signal: AbortSignal.timeout(10000) });
    const id = reference.exec(packet.reason)?.[1];
    assert.ok(id, "Missing login reference");
    assert.equal(reasons(await trace(fixture, id)).hub, "full");
    assert.equal((await admin(fixture, "traces/" + id, false)).status, 401);
    assert.equal((await admin(fixture, "traces/" + randomUUID())).status, 404);
  } finally {
    rejected.end();
  }

  await setDrain(fixture, "/reopen");
  const blocked = survivalRelay.pause("/reserve");
  const failedRef = traceMessage(client);
  client.write("chat_command", { command: "server survival" });
  const reservation = await blocked;
  assert.equal(JSON.parse(reservation.text), "ok");
  reservation.close();
  const failed = await trace(fixture, await failedRef);
  assert.deepEqual(failed.attempts, [{ server: "survival", stage: "reservation", outcome: "rejected" }]);
  assert.ok(failed.stages.some(({ name }) => name === "cancel"));
  assert.equal((await status(fixture.servers.survival)).reserved, 0);

  const output = execFileSync(process.env.HARNESS_TEST_EXE || "target/debug/harness.exe",
    [fixture.file, "trace", failed.trace_id], { env: fixture.env, encoding: "utf8", timeout: 10000 });
  assert.equal(JSON.parse(output).trace_id, failed.trace_id);
  console.log("Routing references resolve candidate exclusions and the failing reservation stage");
}

async function main() {
  const fixture = createFixture();
  prepareConfig(fixture);
  const servers = Object.values(fixture.servers);
  const relays = [];
  let proxy;
  let client;
  try {
    for (const server of servers) {
      relays.push(await relay(server));
      start(server);
    }
    await Promise.all(servers.map((server) => ready(server)));
    proxy = await serveProxy(fixture.file, fixture.env);
    proxy.stderr.pipe(process.stderr, { end: false });
    client = connect("TracePlayer", "hub.test", proxyPort, true);
    await runChecks(fixture, client, relays[1]);
  } finally {
    client?.end();
    if (proxy) await crash(proxy);
    for (const service of relays) service.close();
    await Promise.all(servers.filter((server) => server.child).map(stop));
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
