const fs = require("node:fs");
const path = require("node:path");
const { randomBytes } = require("node:crypto");
const { prepare } = require("./fixture.cjs");
const { createFixture, host } = require("./recovery/fixture.cjs");

function fabric() {
  const server = prepare("fabric", 25643, false);
  fs.rmSync(path.join(server.dir, "mods", "loom-mc1.21.1-0.1.0.jar"), { force: true });
  fs.rmSync(path.join(server.dir, "mods", "harness-player-state-1.0.0.jar"), { force: true });
  fs.copyFileSync(process.env.HARNESS_TEST_FABRIC_ADAPTER ||
    "adapters/fabric/build/libs/harness-fabric-1.21.1-0.1.0.jar",
  path.join(server.dir, "mods", "harness-backend.jar"));
  return server;
}

function paper() {
  const dir = fs.mkdtempSync(path.resolve("build/paper-adapter-"));
  const runtime = process.env.HARNESS_TEST_PAPER_RUNTIME || "build/backend-fixtures/paper-base";
  const launcher = "paper-1.21.1-133.jar";
  for (const name of ["cache", "libraries", "versions"]) {
    fs.cpSync(path.join(runtime, name), path.join(dir, name), { recursive: true });
  }
  fs.copyFileSync(process.env.HARNESS_TEST_PAPER_JAR || "build/backend-fixtures/" + launcher,
    path.join(dir, launcher));
  fs.copyFileSync("../loom/local-server/eula.txt", path.join(dir, "eula.txt"));
  const port = 25644;
  const secret = randomBytes(32).toString("hex");
  const forwardingSecret = randomBytes(32).toString("hex");
  fs.writeFileSync(path.join(dir, "server.properties"), [
    "server-ip=" + host, "server-port=" + port, "online-mode=false", "enforce-secure-profile=false",
    "view-distance=4", "simulation-distance=4", "level-type=minecraft:flat", "spawn-protection=0",
    'generator-settings={"biome":"minecraft:plains","layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:dirt","height":2},{"block":"minecraft:grass_block","height":1}]}',
    "gamemode=creative", "max-players=8", "enable-rcon=false",
  ].join("\n"));
  fs.mkdirSync(path.join(dir, "config"));
  fs.writeFileSync(path.join(dir, "config", "paper-global.yml"), [
    "proxies:", "  velocity:", "    enabled: true", "    online-mode: false",
    "    secret: " + forwardingSecret,
  ].join("\n"));
  const plugin = path.join(dir, "plugins", "HarnessBackend");
  fs.mkdirSync(plugin, { recursive: true });
  fs.copyFileSync(process.env.HARNESS_TEST_PAPER_ADAPTER ||
    "adapters/paper/build/libs/harness-paper-1.21.1-0.1.0.jar",
  path.join(dir, "plugins", "harness-backend.jar"));
  fs.writeFileSync(path.join(plugin, "harness.properties"), `id=paper\nport=${port + 10}\nsecret=${secret}\n`);
  return { id: "paper", dir, port, secret, forwardingSecret, launcher };
}

function backendFixture() {
  const fixture = createFixture();
  const hub = fixture.servers.hub;
  const servers = { hub, fabric: fabric(), paper: paper() };
  let config = fs.readFileSync(fixture.file, "utf8").split("[servers.survival]")[0]
    .replace('"survival.test" = "survival"', '"paper.test" = "paper"\n"fabric.test" = "fabric"')
    .replace(`control = "${host}:${hub.relay}"`, `control = "${host}:${hub.port + 10}"`);
  for (const server of [servers.fabric, servers.paper]) {
    config += [
      `[servers.${server.id}]`,
      `adapter = "${server.id}"`,
      `address = "${host}:${server.port}"`,
      `control = "${host}:${server.port + 10}"`,
      `secret = "${server.secret}"`,
      server.id === "paper" ? `forwarding_secret = "${server.forwardingSecret}"` : 'permission = "network.fabric"',
      "",
    ].join("\n");
  }
  fs.writeFileSync(fixture.file, config);
  return { ...fixture, servers };
}

module.exports = { backendFixture };
