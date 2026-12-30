const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const { delay } = require("./client.cjs");
const { install } = require("./protocol-dialog.cjs");
const { installShowcase } = require("./showcase-dialog.cjs");
const { crash, createFixture, host, proxyPort, ready, serveProxy, start, stop } =
  require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");

async function run() {
  const args = process.argv.slice(2);
  const online = args.includes("--online");
  const portOptions = args.filter(argument => argument.startsWith("--port="));
  assert.ok(portOptions.length <= 1, "Specify at most one --port option");
  const port = portOptions.length === 0 ? proxyPort : Number(portOptions[0].slice("--port=".length));
  const protocols = args.filter(argument => argument !== "--online" && !argument.startsWith("--port=")).map(Number);
  assert.ok(protocols.length > 0 && protocols.every(protocol => Number.isInteger(protocol) && protocol > 767),
    "Pass the experimental Java protocol IDs to enable");
  const fixture = createFixture({ port });
  install(fixture.root);
  installShowcase(fixture.root);
  let config = fs.readFileSync(fixture.file, "utf8");
  if (online) config = config.replace("offline_fixture = true", "offline_fixture = false");
  fs.writeFileSync(fixture.file, `experimental_protocols = [${protocols.join(", ")}]\n` + config);
  const stopFile = path.join(fixture.root, "stop");
  const servers = Object.values(fixture.servers);
  const relays = [];
  let proxy;
  let interrupted = false;
  const interrupt = () => { interrupted = true; };
  process.once("SIGINT", interrupt);
  try {
    for (const server of servers) {
      relays.push(await relay(server));
      start(server);
    }
    await Promise.all(servers.map(server => ready(server)));
    proxy = await serveProxy(fixture.file, fixture.env);
    proxy.stderr.setEncoding("utf8").on("data", chunk => process.stderr.write(chunk));
    console.log(`Vanilla fixture ready at ${host}:${port} (${online ? "Mojang authentication" : "offline fixture"})`);
    console.log(`To stop the fixture, press Ctrl+C or create ${stopFile}`);
    while (!interrupted && !fs.existsSync(stopFile)) {
      assert.equal(proxy.exitCode, null, "The test proxy exited");
      for (const server of servers) {
        assert.equal(server.child.exitCode, null, `${server.id} exited, see ${server.dir}/console.log`);
      }
      await delay(250);
    }
  } finally {
    process.removeListener("SIGINT", interrupt);
    if (proxy) await crash(proxy);
    await Promise.all(servers.filter(server => server.child).map(stop));
    relays.forEach(service => service.close());
  }
}

run().catch(error => { console.error(error); process.exitCode = 1; });
