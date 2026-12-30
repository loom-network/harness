const fs = require("node:fs");
const path = require("node:path");
const readline = require("node:readline");
const { randomUUID } = require("node:crypto");
const { setTimeout: delay } = require("node:timers/promises");
const { listen, probe } = require("./edge.cjs");
const { launch, loomReady, runRole, terminate, waitFor } = require("./runtime.cjs");

const root = path.resolve(__dirname, "..");
const state = path.join(root, "state");
const requested = path.join(state, "stop.request");
const running = path.join(state, "running.json");
const commands = "status | fail <eu|us> | restore <eu|us> | loom <hub|survival> <command> | proxy <eu|us> <command> | stop";

async function startSite(settings, site) {
  if (site.processes.length === 3 && await probe(site.gateway)) return;
  await stopSite(site, false);
  try {
    for (let attempt = 1; attempt <= 4; attempt++) {
      const coordinator = runRole(root, settings, site, process.env, "coordinator");
      try {
        await waitFor(`${site.name} coordinator`, () => coordinator.recent().includes("Coordinator listening"), coordinator, 15000);
        site.processes.push(coordinator);
        break;
      } catch (error) {
        await terminate(coordinator, false);
        if (attempt === 4 || !error.message.includes("pool timed out")) throw error;
        await delay(500);
      }
    }
    const proxy = runRole(root, settings, site, process.env, "proxy");
    site.processes.push(proxy);
    await waitFor(`${site.name} proxy`, () => proxy.recent().includes("Harness listening"), proxy, 30000);
    const gateway = runRole(root, settings, site, process.env, "gateway");
    site.processes.push(gateway);
    await waitFor(`${site.name} gateway`, () => probe(site.gateway), gateway, 15000);
  } catch (error) {
    await stopSite(site, false);
    throw error;
  }
}

async function stopSite(site, graceful) {
  if (graceful) {
    await terminate(site.processes[1], true);
    await Promise.all([terminate(site.processes[2], false), terminate(site.processes[0], false)]);
  } else {
    await Promise.all(site.processes.map(process => terminate(process, false)));
  }
  site.processes.length = 0;
}

async function showSites(sites) {
  const live = await Promise.all(sites.map(site => probe(site.gateway)));
  for (const [index, site] of sites.entries()) {
    const target = live[index] ? site.name : live[1 - index] ? sites[1 - index].name : "none";
    console.log(`${site.name.toUpperCase()} ${site.entry.host}:${site.entry.port} -> ${target.toUpperCase()}`);
  }
}

async function operate(settings, sites, worlds, id) {
  const cli = readline.createInterface({ input: process.stdin, output: process.stdout, prompt: "cluster> " });
  const close = () => cli.close();
  process.once("SIGINT", close);
  process.once("SIGTERM", close);
  const requests = setInterval(() => {
    if (fs.existsSync(requested) && fs.readFileSync(requested, "utf8").trim() === id) close();
  }, 250);
  try {
    console.log("Run /region in Minecraft to check your proxy and world.");
    console.log(commands);
    cli.prompt();
    for await (const line of cli) {
      const [, verb = "", name, command] = line.trim().match(/^(\S+)(?:\s+(\S+))?(?:\s+(.+))?$/) || [];
      const action = verb.toLowerCase();
      const target = name?.toLowerCase();
      const site = sites.find(entry => entry.name === target);
      try {
        if (action === "stop") break;
        if (action === "status") await showSites(sites);
        else if (action === "fail" && site) {
          await stopSite(site, false);
          await showSites(sites);
        } else if (action === "restore" && site) {
          await startSite(settings, site);
          await showSites(sites);
        } else if ((action === "loom" || action === "proxy") && command) {
          const node = action === "loom" ? worlds.get(target) : site?.processes[1];
          if (!node?.alive()) throw new Error(`${target} is offline`);
          node.child.stdin.write(`${command}\n`);
          console.log(`Sent to ${target}. Output in ${node.log}`);
        } else if (action) console.log(commands);
      } catch (error) {
        console.error(error.message);
      }
      cli.prompt();
    }
  } finally {
    cli.close();
    clearInterval(requests);
    process.removeListener("SIGINT", close);
    process.removeListener("SIGTERM", close);
  }
}

async function main() {
  const settings = JSON.parse(fs.readFileSync(path.join(root, "cluster.json"), "utf8"));
  settings.harness = path.join(root, "bin", "harness.exe");
  if (!process.env.HARNESS_CLUSTER_TOKEN || !process.env.HARNESS_ADMIN_TOKEN ||
      !process.env.HARNESS_COORDINATOR_DATABASE_URL) {
    throw new Error("Use Start.ps1 to launch the installed cluster");
  }
  const id = randomUUID();
  fs.writeFileSync(running, JSON.stringify({ id, pid: process.pid }), { flag: "wx" });
  const sites = settings.sites.map(site => ({ ...site, processes: [] }));
  const worlds = new Map();
  const edges = [];
  try {
    for (const world of settings.worlds) {
      const cwd = path.join(root, "loom", world.name);
      const node = launch(settings.java, ["-Xmx2G", "-jar", "loom-1.21.1.jar", "nogui"], cwd,
        process.env, path.join(cwd, "logs", "console.log"));
      worlds.set(world.name, node);
      console.log(`Starting Loom ${world.name}`);
    }
    await Promise.all(settings.worlds.map(world =>
      waitFor(`Loom ${world.name}`, () => loomReady(world), worlds.get(world.name))));
    for (const site of sites) await startSite(settings, site);
    for (const [index, site] of sites.entries()) {
      edges.push(await listen(site.entry, [site, sites[1 - index]]));
    }
    await showSites(sites);
    await operate(settings, sites, worlds, id);
  } finally {
    for (const close of edges) close();
    const siteResults = await Promise.allSettled(sites.map(site => stopSite(site, true)));
    const worldResults = await Promise.allSettled(Array.from(worlds.values(), node => terminate(node, true)));
    const failure = [...siteResults, ...worldResults].find(result => result.status === "rejected");
    if (failure) throw failure.reason;
    fs.unlinkSync(running);
  }
}

main().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
