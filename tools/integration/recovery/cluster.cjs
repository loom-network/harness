const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { randomBytes, randomUUID } = require("node:crypto");
const { connect } = require("../client.cjs");
const { adminPort, crash, host, proxyPort, serveHarness, serveProxy, waitForState } = require("./fixture.cjs");

const coordinatorPort = 25633;
const replacementPort = 25634;
const replacementAdminPort = 25636;
const gatewayPort = 25637;

function clustered(fixture, gateway = false, gatewayHost = host) {
  const env = {
    ...fixture.env,
    HARNESS_CLUSTER_TOKEN: randomBytes(32).toString("hex"),
  };
  const ledger = path.resolve(fixture.root, "ledger.json");
  const base = fs.readFileSync(fixture.file, "utf8");
  const nodes = { first: randomUUID(), second: randomUUID() };
  const entry = `${gatewayHost.includes(":") ? `[${gatewayHost}]` : gatewayHost}:${gatewayPort}`;
  const ingress = gateway ? [
    `replacement = "${entry}"`,
    "[cluster.gateway]",
    `listen = "${entry}"`,
    "proxies = [",
    `  {game = "${host}:${proxyPort}", admin = "${host}:${adminPort}"},`,
    `  {game = "${host}:${replacementPort}", admin = "${host}:${replacementAdminPort}"},`,
    "]",
    "",
  ].join("\n") : "";
  const config = (name, port, admin) => {
    const file = path.join(fixture.root, name + ".toml");
    const listeners = base
      .replace(`listen = "${host}:${proxyPort}"`, `listen = "${host}:${port}"`)
      .replace(`admin_listen = "${host}:${adminPort}"`, `admin_listen = "${host}:${admin}"`);
    fs.writeFileSync(file, listeners +
      `\n[cluster]\naddress = "${host}:${coordinatorPort}"\nstate = ${JSON.stringify(ledger)}\nid = "${nodes[name]}"\n` + ingress);
    return file;
  };
  const first = config("first", proxyPort, adminPort);
  const second = config("second", replacementPort, replacementAdminPort);
  let coordinator;
  let replacement;
  function read() {
    return fs.existsSync(ledger) ? JSON.parse(fs.readFileSync(ledger, "utf8")) : {};
  }
  return {
    env,
    nodes,
    gatewayPort,
    async start() {
      coordinator = await serveHarness([first, "coordinator"], "Coordinator listening", env);
      replacement = await serveProxy(second, env);
    },
    async restartCoordinator() {
      await crash(coordinator);
      coordinator = await serveHarness([first, "coordinator"], "Coordinator listening", env);
    },
    async stop() {
      if (replacement) await crash(replacement);
      if (coordinator) await crash(coordinator);
    },
    openSource: (executable) => serveProxy(first, executable ? { ...env, HARNESS_TEST_EXE: executable } : env),
    route: (player) => read().handoffs?.[player],
    lease: (player) => read().leases?.[player],
    queued: (player) => read().waiting?.entries?.[player],
    async drain(port) {
      const result = await fetch(`http://${host}:${port}/proxy-drain`, {
        method: "POST",
        headers: { Authorization: "Bearer " + env.HARNESS_ADMIN_TOKEN },
        signal: AbortSignal.timeout(5000),
      });
      assert.equal(result.status, 200);
      assert.equal((await result.json()).draining, true);
    },
    async moved(client) {
      const [packet] = await once(client, "transfer", { signal: AbortSignal.timeout(15000) });
      assert.equal(packet.host, gatewayHost);
      assert.equal(packet.port, gatewayPort);
    },
    async waitForLease(player) {
      await waitForState("crashed proxy lease expiry", () => {
        const lease = read().leases?.[player];
        return !lease || lease.expires <= Math.floor(Date.now() / 1000);
      });
    },
    async rejectsDuplicate(name) {
      const duplicate = connect(name, "hub.test", replacementPort, true);
      try {
        const [response] = await once(duplicate, "disconnect", { signal: AbortSignal.timeout(8000) });
        assert.match(response.reason, /already connected/i);
      } finally {
        duplicate.end();
      }
    },
    replacementPort,
    replacementAdminPort,
  };
}

module.exports = { clustered };
