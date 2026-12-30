const assert = require("node:assert/strict");
const fs = require("node:fs");
const { once } = require("node:events");
const data = require("../../../loom/tools/stress/build/node_modules/minecraft-data");
const { connect } = require("./client.cjs");
const { connectModern, entered } = require("./protocol-bridge.cjs");
const {
  consoleCommand, crash, createFixture, proxyPort, ready, serveProxy, start, stop, waitForState,
} = require("./recovery/fixture.cjs");
const { relay } = require("./recovery/relay.cjs");
const { click, observe, verifyChest, verifyCreative } = require("./inventory-actions.cjs");
const { installShowcase } = require("./showcase-dialog.cjs");
const { verifyMenuInventory } = require("./menu-inventory.cjs");

async function chat(client, location) {
  const modern = data(client.version).version.version >= 770;
  for (const [index, message] of [`Checking ${location} chat`, `Still on ${location}`].entries()) {
    const echo = once(client, "player_chat", { signal: AbortSignal.timeout(5000) });
    client.chat(message);
    const [packet] = await echo;
    assert.equal(packet.plainMessage, message);
    assert.equal(packet.senderUuid, client.uuid);
    if (modern) assert.equal(packet.globalIndex, index);
  }
}

async function verify(fixture, version) {
  const client = version === "1.21.1"
    ? connect("Inventory1211", "hub.test", proxyPort, true)
    : connectModern(version, { username: "I" + version.replaceAll(".", "") });
  const view = observe(client);
  const { diamond, oak_log: log, oak_planks: planks } = data(version).itemsByName;
  const locate = item => view.items.findIndex(stack => stack?.itemId === item.id);
  try {
    await entered(client, "hub");
    await chat(client, "hub");
    const hub = fixture.servers.hub;
    await consoleCommand(hub, `gamemode survival ${client.username}`);
    await verifyMenuInventory(client, view, hub);
    await consoleCommand(hub, `give ${client.username} diamond 7`);
    await consoleCommand(hub, `give ${client.username} oak_log 1`);
    await waitForState("starter items", () => locate(diamond) >= 0 && locate(log) >= 0, 5000);

    const source = locate(diamond);
    const moved = 31;
    const diamonds = view.items[source];
    assert.equal(diamonds.itemCount, 7);
    assert.ok(!view.items[moved]?.itemCount);
    await click(client, view, source, undefined, diamonds);
    assert.equal(view.carriedItem.itemId, diamond.id);
    assert.equal(view.carriedItem.itemCount, 7);
    assert.equal(view.items[source].itemCount, 0);
    await click(client, view, moved, diamonds);
    assert.equal(view.items[moved].itemCount, 7);
    assert.equal(view.carriedItem.itemCount, 0);

    const logSlot = locate(log);
    const stack = view.items[logSlot];
    await click(client, view, logSlot, undefined, stack);
    await click(client, view, 1, stack);
    assert.equal(view.items[0].itemId, planks.id);
    assert.equal(view.items[0].itemCount, 4);
    await click(client, view, 0, undefined, view.items[0]);
    assert.equal(view.items[1].itemCount, 0);
    assert.equal(view.carriedItem.itemCount, 4);
    await click(client, view, logSlot, view.carriedItem);
    assert.equal(view.carriedItem.itemCount, 0);

    const transfer = entered(client, "survival");
    client.write("chat_command", { command: "server survival" });
    await transfer;
    assert.deepEqual(view.items.map(item => item?.itemId).filter(id => id !== undefined).sort(),
      [diamond.id, planks.id].sort());
    assert.equal(view.items[moved].itemCount, 7);
    assert.equal(view.items[logSlot].itemCount, 4);
    await chat(client, "survival");
    await verifyChest(client, view, fixture.servers.survival);
    await verifyCreative(client, view, fixture.servers.survival);
    console.log(`${version} verified crafting, chest transfers, creative slots, and chat through Loom`);
  } finally {
    client.end();
  }
}

async function run() {
  const fixture = createFixture();
  installShowcase(fixture.root);
  const config = fs.readFileSync(fixture.file, "utf8");
  fs.writeFileSync(fixture.file, "experimental_protocols = [768, 769, 770, 771, 774, 775, 778, 779]\n" + config);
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
    for (const version of process.argv.slice(2).length ? process.argv.slice(2)
      : ["1.21.1", "1.21.3", "1.21.4", "1.21.5", "1.21.6", "1.21.11", "26.1.2"]) {
      await verify(fixture, version);
    }
  } finally {
    if (proxy) await crash(proxy);
    await Promise.all(Object.values(fixture.servers).filter(server => server.child).map(stop));
    relays.forEach(service => service.close());
  }
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
