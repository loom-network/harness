const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { randomBytes } = require("node:crypto");
const { prepare, start, stop } = require("../fixture.cjs");
const { delay } = require("../client.cjs");

const host = "127.0.0.1";
const proxyPort = 25630;
const adminPort = 25635;
const names = ["hub", "survival"];

function request(server, route, body) {
  return fetch(`http://${host}:${server.port + 10}${route}`, {
    method: "POST",
    body,
    headers: { Authorization: "Bearer " + server.secret, "Content-Type": "application/json" },
    signal: AbortSignal.timeout(6500),
  });
}

async function waitForState(description, predicate, milliseconds = 30000) {
  const deadline = Date.now() + milliseconds;
  for (;;) {
    const state = await predicate();
    if (state) return state;
    assert.ok(Date.now() < deadline, "Timed out waiting for " + description);
    await delay(125);
  }
}

async function status(server) {
  const result = await request(server, "/health", "null");
  assert.equal(result.status, 200);
  return result.json();
}

async function ready(server, before) {
  return waitForState(server.id + " readiness", async () => {
    if (exited(server.child)) {
      const log = fs.readFileSync(path.join(server.dir, "console.log"), "utf8");
      const errors = log.split(/\r?\n/).filter(line => /ERROR|Caused by:/.test(line));
      assert.fail(server.id + " exited during startup\n" + errors.slice(-8).join("\n"));
    }
    const health = await status(server).catch(() => undefined);
    return health?.ready && health.boot !== before && health;
  }, 120000);
}

function exited(child) {
  return child.exitCode !== null || child.signalCode !== null;
}

async function crash(child) {
  if (exited(child)) return;
  const closed = once(child, "exit", { signal: AbortSignal.timeout(15000) });
  child.kill();
  await closed;
}

async function serveHarness(args, banner, env = process.env) {
  const proxy = spawn(env.HARNESS_TEST_EXE || process.env.HARNESS_TEST_EXE || "target/debug/harness.exe", args, {
    env,
    stdio: ["ignore", "ignore", "pipe"],
  });
  let log = "";
  proxy.stderr.setEncoding("utf8").on("data", (data) => { log += data; });
  try {
    await waitForState(banner, () => {
      assert.ok(!exited(proxy), log);
      return log.includes(banner);
    });
    return proxy;
  } catch (error) {
    await crash(proxy);
    throw error;
  }
}

function serveProxy(file, env) {
  return serveHarness([file], "Harness listening", env);
}

async function history(player, port, env) {
  const response = await fetch(`http://${host}:${port}/history/${player}`, {
    headers: { Authorization: "Bearer " + env.HARNESS_ADMIN_TOKEN },
    signal: AbortSignal.timeout(5000),
  });
  assert.equal(response.status, 200);
  return response.json();
}

async function consoleCommand(server, line) {
  const file = path.join(server.dir, "console.log");
  const offset = fs.statSync(file).size;
  const marker = "checkpoint-test-" + Math.random().toString(36).slice(2);
  server.child.stdin.write(line + "\nsay " + marker + "\n");
  await waitForState("Loom command " + line, () => {
    if (exited(server.child)) throw new Error(server.id + " exited");
    return fs.readFileSync(file).subarray(offset).includes(marker);
  });
}

function createFixture({ port = proxyPort } = {}) {
  assert.ok(Number.isInteger(port) && port >= 1024 && port <= 65490, "Invalid fixture port");
  const offset = port - proxyPort;
  fs.mkdirSync("build", { recursive: true });
  const root = fs.mkdtempSync("build/handoff-fixture-");
  const state = path.resolve(root, "state");
  process.env.HARNESS_STATE_TEST = "1";
  process.env.HARNESS_STATE_DIR = state;
  const servers = Object.fromEntries(names.map((id, index) => [
    id, { ...prepare(id, 25641 + index + offset, index === 1), relay: 25631 + index + offset },
  ]));
  const launcher = "loom-1.21.1.jar";
  const runtime = process.env.HARNESS_TEST_LOOM_RUNTIME ||
    path.join("..", "loom", "engine-patches", "build", "runtime-1.21.1");
  const patchedJar = ".fabric/remappedJars/minecraft-1.21.1-0.16.14/server-intermediary.jar";
  for (const server of Object.values(servers)) {
    server.launcher = launcher;
    for (const file of [launcher, patchedJar]) {
      const destination = path.join(server.dir, file);
      fs.mkdirSync(path.dirname(destination), { recursive: true });
      fs.copyFileSync(path.join(runtime, file), destination);
    }
  }
  const config = [
    `listen = "${host}:${port}"`,
    `admin_listen = "${host}:${adminPort + offset}"`,
    "offline_fixture = true",
    'lobby = "hub"',
    "[hosts]",
    '"survival.test" = "survival"',
  ];
  for (const server of Object.values(servers)) {
    config.push(
      "[servers." + server.id + "]",
      `address = "${host}:${server.port}"`,
      `control = "${host}:${server.relay}"`,
      'secret = "' + server.secret + '"',
    );
  }
  const file = path.join(root, "harness.toml");
  fs.writeFileSync(file, config.join("\n"));
  const env = { ...process.env, HARNESS_ADMIN_TOKEN: randomBytes(32).toString("hex") };
  return { file, root, state, servers, env, journal: file.replace(/\.toml$/, ".handoffs") };
}

module.exports = { adminPort, crash, consoleCommand, createFixture, delay, history, host, names,
  proxyPort, ready, request, serveHarness, serveProxy, start, status, stop, waitForState };
