const assert = require("node:assert/strict");
const { randomBytes } = require("node:crypto");
const fs = require("node:fs");
const net = require("node:net");
const { once } = require("node:events");
const path = require("node:path");
const readline = require("node:readline");
const { connect, command, waitFor } = require("../../tools/integration/client.cjs");
const { verifyFailover } = require("../../tools/integration/postgres-failover.cjs");
const { listen, reachable } = require("../../tools/integration/regional-ingress.cjs");
const { createFixture, host, ready, start, status, stop } =
  require("../../tools/integration/recovery/fixture.cjs");
const { createSites, boot, stopSite } = require("./sites.cjs");

const commands = "status | fail eu | fail us | restore eu | restore us | verify | stop";

async function checkPorts() {
  const ports = [25800, 25801, 25820, 25821, 25822, 25823, 25824, 25825, 25826, 25827, 25831, 25832, 25841, 25842];
  const checks = await Promise.allSettled(ports.map(async port => {
    const server = net.createServer();
    server.listen(port, host);
    await once(server, "listening");
    await new Promise(resolve => server.close(resolve));
  }));
  const busy = ports.filter((_, index) => checks[index].status === "rejected");
  assert.equal(busy.length, 0, `Regional demo ports are unavailable: ${busy.join(", ")}`);
}

async function describe(sites, print) {
  const healthy = await Promise.all(sites.map(site => reachable(site.gateway)));
  for (const [index, site] of sites.entries()) {
    const active = healthy[index] ? site.region : healthy[1 - index] ? sites[1 - index].region : "none";
    print(`${site.region.toUpperCase()} | ${healthy[index] ? "ready" : "offline"} | ${host}:${site.edge} routes to ${active.toUpperCase()}`);
  }
}

async function testPreferredSites(sites) {
  const suffix = randomBytes(3).toString("hex");
  for (const site of sites) {
    const client = connect(`${site.region}Probe${suffix}`, "hub.test", site.edge, true);
    try {
      await waitFor(client, `${site.region.toUpperCase()} proxy`);
      await command(client, "region", `${site.region.toUpperCase()} proxy`);
    } finally {
      client.end();
    }
  }
}

async function verify(sites, fixture, env, print) {
  const counts = await Promise.all(Object.values(fixture.servers).map(status));
  assert.ok(counts.every(server => server.players === 0), "Disconnect from the demo before running verify");
  for (const site of sites) await boot(site, env);
  print("Verifying preferred EU and US routes, duplicate-session rejection, and EU site loss.");
  await testPreferredSites(sites);
  try {
    await verifyFailover(sites, env, fixture, sites[0].edge);
    print("PASS Both preferred routes worked. The EU address failed over to US and recovered inventory and queue order.");
  } finally {
    await boot(sites[0], env);
  }
  await describe(sites, print);
}

async function operate(sites, fixture, env, print) {
  const prompt = readline.createInterface({ input: process.stdin, output: process.stdout, prompt: "region-demo> " });
  const close = () => prompt.close();
  process.once("SIGINT", close);
  process.once("SIGTERM", close);
  try {
    print(commands);
    prompt.prompt();
    for await (const line of prompt) {
      const [action, region] = line.trim().toLowerCase().split(/\s+/);
      const site = sites.find(entry => entry.region === region);
      if (action === "stop") break;
      try {
        if (action === "status") await describe(sites, print);
        else if (action === "fail" && site) {
          await stopSite(site);
          await describe(sites, print);
        } else if (action === "restore" && site) {
          await boot(site, env);
          await describe(sites, print);
        } else if (action === "verify") await verify(sites, fixture, env, print);
        else if (action) print(commands);
      } catch (error) {
        print(error.message);
      }
      prompt.prompt();
    }
  } finally {
    prompt.close();
    process.removeListener("SIGINT", close);
    process.removeListener("SIGTERM", close);
  }
}

async function run() {
  const [root, mode] = process.argv.slice(2);
  assert.ok(root && fs.statSync(root).isDirectory(), "Start the demo with Start.ps1");
  assert.ok(process.env.HARNESS_COORDINATOR_DATABASE_URL, "A PostgreSQL coordinator URL is required");
  const print = line => {
    console.log(line);
    fs.appendFileSync(path.join(root, "demo.log"), `${line}\n`);
  };
  await checkPorts();
  const fixture = createFixture({ port: 25820 });
  const sites = createSites(root, fixture.servers);
  const env = { ...fixture.env, HARNESS_CLUSTER_TOKEN: randomBytes(32).toString("hex") };
  const servers = Object.values(fixture.servers);
  const survival = path.join(fixture.servers.survival.dir, "server.properties");
  const properties = fs.readFileSync(survival, "utf8");
  fs.writeFileSync(survival, properties.replace(/^max-players=\d+$/m, "max-players=1"));
  const edges = [];
  try {
    for (const server of servers) {
      print(`Starting Loom ${server.id}. Logs at ${server.dir}`);
      start(server);
    }
    await Promise.all(servers.map(server => ready(server)));
    for (const site of sites) await boot(site, env);
    for (const [index, site] of sites.entries()) {
      edges.push(await listen(site.edge, [site, sites[1 - index]]));
    }
    if (mode === "--verify") await verify(sites, fixture, env, print);
    else await describe(sites, print);
    print("Join either address in Minecraft and run /region or /server survival.");
    print(`Example logs and generated site configs: ${root}`);
    await operate(sites, fixture, env, print);
  } finally {
    for (const close of edges) close();
    await Promise.allSettled(sites.map(stopSite));
    await Promise.allSettled(servers.filter(server => server.child).map(stop));
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
