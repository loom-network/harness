const assert = require("node:assert/strict");
const { on } = require("node:events");
const data = require("../../../loom/tools/stress/build/node_modules/minecraft-data");
const { clickSlot, waitForMenu } = require("./protocol-dialog.cjs");
const { consoleCommand, waitForState } = require("./recovery/fixture.cjs");

async function contents(client, window) {
  for await (const [packet] of on(client, "window_items", { signal: AbortSignal.timeout(8000) })) {
    if (packet.windowId === window) return packet;
  }
}

function assertStack(items, slot, id, count) {
  assert.equal(items[slot].itemId, id);
  assert.equal(items[slot].itemCount, count);
}

async function verifyMenuInventory(client, view, server) {
  const { grass_block: grass, stone } = data(client.version).itemsByName;
  const player = client.username;
  await consoleCommand(server, `item replace entity ${player} hotbar.0 with minecraft:grass_block 5`);
  await consoleCommand(server, `item replace entity ${player} inventory.0 with minecraft:stone 3`);
  await waitForState("player inventory", () =>
    view.items[36]?.itemId === grass.id && view.items[9]?.itemId === stone.id);

  const pending = waitForMenu(client, /Showcase/);
  client.write("chat_command", { command: "showcase" });
  const grid = await pending;
  assert.equal(grid.contents.items.length, 45, "Menu contents must only address the top five rows");
  assertStack(view.items, 36, grass.id, 5);
  assertStack(view.items, 9, stone.id, 3);

  await consoleCommand(server, `item replace entity ${player} hotbar.0 with minecraft:grass_block 6`);
  const hotbar = grid.contents.items.length + 27;
  const correction = contents(client, grid.window.windowId);
  const inventory = contents(client, 0);
  clickSlot(client, client.version, grid, hotbar);
  const [menu, restored] = await Promise.all([correction, inventory]);
  assert.equal(menu.items.length, 45, "Click correction must leave the shared rows alone");
  assert.equal(menu.carriedItem.itemCount, 0);
  assertStack(restored.items, 36, grass.id, 6);
  assertStack(restored.items, 9, stone.id, 3);

  client.write("close_window", { windowId: grid.window.windowId });
  const reopened = waitForMenu(client, /Showcase/);
  client.write("chat_command", { command: "showcase" });
  client.write("close_window", { windowId: (await reopened).window.windowId });
  assertStack(view.items, 36, grass.id, 6);
  await consoleCommand(server, `clear ${player} minecraft:grass_block`);
  await consoleCommand(server, `clear ${player} minecraft:stone`);
  await waitForState("menu test inventory cleared", () =>
    !view.items[36]?.itemCount && !view.items[9]?.itemCount);
  console.log(`${client.version} retained player inventory when opening, clicking and closing Showcase`);
}

module.exports = { verifyMenuInventory };
