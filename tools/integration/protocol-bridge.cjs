const assert = require("node:assert/strict");
const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const path = require("node:path");
const mc = require("../../../loom/tools/stress/build/node_modules/minecraft-protocol");
const { connect, waitFor } = require("./client.cjs");
const {
  crash, createFixture, host, proxyPort, ready, serveProxy, start, stop,
} = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");
const { install, verifyModern, verifyLegacy, verifyVirtualMenu } = require("./protocol-dialog.cjs");
const { installShowcase, verifyNativeShowcase, verifyLegacyShowcase } = require("./showcase-dialog.cjs");

function connectModern(version, options = {}) {
  const reportsPlayerLoaded = !["1.21.2", "1.21.3"].includes(version);
  const client = mc.createClient({
    host,
    port: proxyPort,
    version,
    auth: "offline",
    username: "Bridge" + version.replaceAll(".", ""),
    ...options,
  });
  client.on("error", error => console.error(error));
  client.on("disconnect", packet => console.error("Login disconnect", packet.reason));
  client.on("kick_disconnect", packet => console.error("Play disconnect", packet.reason));
  client.on("ping", packet => client.write("pong", packet));
  client.on("position", packet => {
    client.write("teleport_confirm", { teleportId: packet.teleportId });
    client.write("position", { x: packet.x, y: packet.y, z: packet.z, flags: 1 });
    if (reportsPlayerLoaded) client.write("player_loaded", {});
  });
  client.on("chunk_batch_finished", () =>
    client.write("chunk_batch_received", { chunksPerTick: 10 }));
  return client;
}

function entered(client, server) {
  const world = new Promise((resolve, reject) => {
    const remaining = new Set(["position", "map_chunk", "declare_commands"]);
    let started = false;
    function finish(error) {
      clearTimeout(timer);
      client.off("packet", received);
      client.off("end", closed);
      if (error) reject(error);
      else resolve();
    }
    function received(_packet, { name }) {
      if (name === "login") started = true;
      if (started && remaining.delete(name) && remaining.size === 0) finish();
    }
    function closed() {
      finish(new Error("Disconnected before " + server + " sent " + [...remaining].join(", ")));
    }
    const timer = setTimeout(closed, 15000);
    client.on("packet", received);
    client.once("end", closed);
  });
  return Promise.all([
    waitFor(client, "Connected to " + server),
    world,
  ]);
}

async function enterBoth(client) {
  await entered(client, "hub");
  const transfer = entered(client, "survival");
  client.write("chat_command", { command: "server survival" });
  await transfer;
}

async function modern(version, expectedCallbacks) {
  const client = connectModern(version);
  try {
    await enterBoth(client);
    console.log(`${version} entered both 1.21.1 Loom worlds and received their command trees`);
    await verifyModern(client, version, expectedCallbacks);
    await verifyVirtualMenu(client, version);
    await verifyNativeShowcase(client, version);
  } finally {
    client.end();
  }
}

async function legacy(version) {
  const client = version === "1.21.1"
    ? connect("LegacyBridge", "hub.test", proxyPort) : connectModern(version);
  try {
    await enterBoth(client);
    console.log(`${version} connected and switched through the same listener`);
    await verifyLegacy(client, version);
    if (version !== "1.21.1") await verifyVirtualMenu(client, version);
    await verifyLegacyShowcase(client, version);
  } finally {
    client.end();
  }
}

async function run() {
  const fixture = createFixture();
  install(fixture.root);
  installShowcase(fixture.root);
  const config = fs.readFileSync(fixture.file, "utf8");
  fs.writeFileSync(fixture.file, "experimental_protocols = [768, 769, 770, 771, 772, 773, 774, 775, 776]\n" + config);
  const relays = [];
  let proxy;
  try {
    for (const server of Object.values(fixture.servers)) {
      relays.push(await relay(server));
      start(server);
    }
    await Promise.all(Object.values(fixture.servers).map(server => ready(server)));
    proxy = await serveProxy(fixture.file, fixture.env);
    proxy.stderr.setEncoding("utf8").on("data", data => process.stderr.write(data));
    let callbacks = 0;
    for (const [version, protocol] of [
      ["1.21.6", 771], ["1.21.8", 772], ["1.21.9", 773], ["1.21.11", 774], ["26.1.2", 775],
    ]) {
      const pong = await mc.ping({ host, port: proxyPort, version });
      assert.equal(pong.version.protocol, protocol);
      await modern(version, ++callbacks);
    }
    // The patched 26.1 codec runs in its own process to isolate the library's codec cache.
    const probe = spawn(process.execPath, [path.join(__dirname, "protocol-probe-776.cjs"), String(++callbacks)],
      { stdio: "inherit" });
    const [code] = await once(probe, "exit");
    assert.equal(code, 0, "Protocol 776 probe failed");
    for (const [version, protocol] of [["1.21.3", 768], ["1.21.4", 769], ["1.21.5", 770]]) {
      const pong = await mc.ping({ host, port: proxyPort, version });
      assert.equal(pong.version.protocol, protocol);
      await legacy(version);
    }
    await legacy("1.21.1");
  } finally {
    if (proxy) await crash(proxy);
    await Promise.all(Object.values(fixture.servers).filter(server => server.child).map(stop));
    relays.forEach(service => service.close());
  }
}

if (require.main === module) {
  run().catch(error => {
    console.error(error);
    process.exitCode = 1;
  });
}

module.exports = { connectModern, entered };
