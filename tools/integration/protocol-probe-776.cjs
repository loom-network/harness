const assert = require("node:assert/strict");
const { once } = require("node:events");
const { createConnection } = require("node:net");
const minecraftData = require("../../../loom/tools/stress/build/node_modules/minecraft-data");
const { connectModern, entered } = require("./protocol-bridge.cjs");
const { host, proxyPort } = require("./recovery/fixture.cjs");
const { verifyModern, verifyVirtualMenu } = require("./protocol-dialog.cjs");
const { verifyNativeShowcase } = require("./showcase-dialog.cjs");

const version = "26.1.2";
const protocol = 776;
const label = "26.2 protocol probe";
const expectedCallbacks = Number(process.argv[2]);

// The protocol dataset ends at 775. Protocol 776 shares its packet identities
// and adds these fields to the login packets used by this fixture.
function codecs() {
  const { login, play } = minecraftData(version).protocol;
  const success = structuredClone(login.toClient.types.packet_success);
  success[1].push({ name: "serverSession", type: "UUID" });
  const join = structuredClone(play.toClient.types.packet_login);
  join[1].splice(-1, 0, { name: "encryptedConnection", type: "bool" });
  return { "26.1": {
    login: { toClient: { types: { packet_success: success } } },
    play: { toClient: { types: { packet_login: join } } },
  } };
}

async function run() {
  assert.ok(Number.isInteger(expectedCallbacks) && expectedCallbacks > 0);
  const client = connectModern(version, {
    username: "Bridge776",
    customPackets: codecs(),
    connect(client) {
      const write = client.write.bind(client);
      client.write = (name, packet) => write(name, name === "set_protocol" ? { ...packet, protocolVersion: protocol } : packet);
      client.setSocket(createConnection(proxyPort, host));
    },
  });
  const next = event => once(client, event, { signal: AbortSignal.timeout(15000) });
  try {
    const [[success], [login]] = await Promise.all([next("success"), next("login"), entered(client, "hub")]);
    assert.match(success.serverSession, /^[\da-f]{8}-[\da-f]{4}-4[\da-f]{3}-[\da-f]{4}-[\da-f]{12}$/i);
    assert.equal(login.encryptedConnection, false);
    const switched = entered(client, "survival");
    client.write("chat_command", { command: "server survival" });
    await switched;
    console.log(`${label} entered both Loom worlds and received their command trees`);
    await verifyModern(client, version, expectedCallbacks, label);
    // ViaVersion's 26.2 item registry orders the trial key at 1533.
    await verifyVirtualMenu(client, label, 1533);
    await verifyNativeShowcase(client, version, label);
  } finally {
    client.end();
  }
}

run().catch(error => { console.error(error); process.exitCode = 1; });
