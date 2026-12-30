const { randomUUID } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const {
  crash, host, serveHarness, serveProxy, waitForState,
} = require("../../tools/integration/recovery/fixture.cjs");
const { reachable } = require("../../tools/integration/regional-ingress.cjs");

const ports = {
  eu: { edge: 25800, game: 25820, coordinator: 25821, gateway: 25822, admin: 25825 },
  us: { edge: 25801, game: 25823, coordinator: 25824, gateway: 25827, admin: 25826 },
};
const versions = "[768, 769, 770, 771, 772, 773, 774, 775, 776, 777, 778, 779]";

function backendConfig(servers) {
  return Object.values(servers).flatMap(server => [
    `[servers.${server.id}]`,
    `address = "${host}:${server.port}"`,
    `control = "${host}:${server.port + 10}"`,
    `secret = "${server.secret}"`,
  ]);
}

function writeRegionAddon(directory, region) {
  const addon = path.join(directory, "addons", "region");
  const language = path.join(addon, "lang");
  fs.mkdirSync(language, { recursive: true });
  fs.copyFileSync(path.join(__dirname, "region.ts"), path.join(addon, "index.ts"));
  fs.writeFileSync(path.join(language, "en_us.json"), JSON.stringify({
    "region.active": `<gold>${region.toUpperCase()} proxy</gold> <dark_gray>·</dark_gray> <gray>World</gray> <aqua><server></aqua>`,
    "region.help": "Show the proxy region and current Loom world",
  }, null, 2));
}

function createSites(root, servers) {
  const namespace = `regional-demo-${randomUUID()}`;
  return Object.entries(ports).map(([region, address]) => {
    const { edge, game, coordinator, gateway, admin } = address;
    const directory = path.join(root, region);
    const file = path.join(directory, "harness.toml");
    const id = randomUUID();
    writeRegionAddon(directory, region);
    fs.writeFileSync(file, [
      `listen = "${host}:${game}"`,
      `admin_listen = "${host}:${admin}"`,
      "offline_fixture = true",
      `experimental_protocols = ${versions}`,
      'lobby = "hub"',
      ...backendConfig(servers),
      "[cluster]",
      `address = "${host}:${coordinator}"`,
      `id = "${id}"`,
      `postgres_namespace = "${namespace}"`,
      `replacement = "${host}:${edge}"`,
      "[cluster.gateway]",
      `listen = "${host}:${gateway}"`,
      `proxies = [{game = "${host}:${game}", admin = "${host}:${admin}"}]`,
      "",
    ].join("\n"));
    return { ...address, region, id, directory, file, processes: [] };
  });
}

function capture(site, role, child) {
  site.processes.push(child);
  const file = path.join(site.directory, `${role}.log`);
  child.stderr.on("data", entry => fs.appendFileSync(file, entry));
}

async function startCoordinator(site, env) {
  const args = [site.file, "coordinator", "--control-only"];
  for (let attempt = 1; ; attempt++) {
    try {
      return await serveHarness(args, "Coordinator listening", env);
    } catch (error) {
      if (attempt === 4 || !error.message.includes("pool timed out")) throw error;
      await delay(500);
    }
  }
}

async function boot(site, env) {
  if (site.processes.length === 3 && await reachable(site.gateway)) return;
  await stopSite(site);
  try {
    capture(site, "coordinator", await startCoordinator(site, env));
    capture(site, "proxy", await serveProxy(site.file, env));
    capture(site, "gateway", await serveHarness([site.file, "gateway"], "Gateway listening", env));
    await waitForState(`${site.region} site readiness`, () => reachable(site.gateway));
  } catch (error) {
    await stopSite(site);
    throw error;
  }
}

async function stopSite(site) {
  await Promise.all(site.processes.map(crash));
  site.processes.length = 0;
}

module.exports = { createSites, boot, stopSite };
