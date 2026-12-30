const assert = require("node:assert/strict");
const { once } = require("node:events");
const data = require("../../../loom/tools/stress/build/node_modules/minecraft-data");
const { waitFor } = require("./client.cjs");
const { consoleCommand } = require("./recovery/fixture.cjs");

const empty = { itemCount: 0 };
const deadline = () => ({ signal: AbortSignal.timeout(7000) });

function observe(client) {
  const view = { items: [], windowId: 0, stateId: 0 };
  client.on("position", position => { view.position = position; });
  client.on("window_items", packet => {
    if (packet.windowId === 0) Object.assign(view, packet);
  });
  client.on("set_slot", packet => {
    if (packet.windowId === 0) {
      view.items[packet.slot] = packet.item;
      view.stateId = packet.stateId;
    } else if (packet.windowId === -2) {
      updateInventory(packet.slot, packet.item);
    }
  });
  client.on("set_player_inventory", packet => updateInventory(packet.slotId, packet.contents));

  function updateInventory(index, stack) {
    const slot = index < 9 ? index + 36 : index;
    view.items[slot] = stack;
  }
  return view;
}

async function click(client, view, slot, changedStack, carriedStack, mode = 0) {
  const { version } = client;
  const hashed = data(version).version.version >= 770;
  function prediction(stack) {
    if (!hashed) return stack ?? empty;
    if (stack == null) return undefined;
    const { itemId, itemCount } = stack;
    return { itemId, itemCount, components: [], removeComponents: [] };
  }
  const sync = once(client, "window_items", deadline());
  client.write("window_click", {
    windowId: view.windowId,
    stateId: version === "1.21.1" ? -1 : view.stateId,
    slot,
    mouseButton: 0,
    mode,
    changedSlots: mode === 0 ? [{ location: slot, item: prediction(changedStack) }] : [],
    cursorItem: prediction(carriedStack),
  });
  const [snapshot] = await sync;
  assert.equal(snapshot.windowId, view.windowId);
  return snapshot;
}

async function verifyChest(client, view, server) {
  const item = data(client.version).itemsByName.copper_ingot.id;
  const location = {
    x: Math.floor(view.position.x), y: Math.floor(view.position.y), z: Math.floor(view.position.z) + 2,
  };
  await consoleCommand(server, `setblock ${location.x} ${location.y} ${location.z} chest{Items:[{Slot:0b,id:"minecraft:copper_ingot",count:11}]}`);
  const opened = once(client, "open_window", deadline());
  const items = once(client, "window_items", deadline());
  client.write("block_place", {
    hand: data(client.version).version.version >= 775 ? "main_hand" : 0,
    location, direction: 1, cursorX: 0.5, cursorY: 0.5, cursorZ: 0.5,
    insideBlock: false, worldBorderHit: false, sequence: 1,
  });
  const [[screen], [initial]] = await Promise.all([opened, items]);
  assert.equal(initial.windowId, screen.windowId);
  assert.ok(screen.windowId > 0 && screen.windowId < 101);
  assert.equal(initial.items[0].itemId, item);
  assert.equal(initial.items[0].itemCount, 11);
  try {
    const taken = await click(client, initial, 0, undefined, undefined, 1);
    assert.equal(taken.items[0].itemCount, 0);
    const moved = taken.items.findIndex((stack, index) => index >= 27 && stack.itemId === item);
    assert.ok(moved >= 27);
    assert.equal(taken.items[moved].itemCount, 11);
    const returned = await click(client, taken, moved, undefined, undefined, 1);
    assert.equal(returned.items[0].itemCount, 11);
    assert.equal(returned.items[moved].itemCount, 0);
  } finally {
    client.write("close_window", { windowId: screen.windowId });
  }
}

async function verifyCreative(client, view, server) {
  const version = data(client.version);
  const modern = version.version.version >= 770;
  const slot = 44;
  const item = version.itemsByName.iron_ingot.id;
  const name = "Bridge creative sample";
  const text = { type: "string", value: name };
  const components = [{ type: "custom_name", data: modern ? networkString(name) : text }];
  const stack = { itemId: item, itemCount: 7, addedComponentCount: 1,
    removedComponentCount: 0, components, removeComponents: [] };
  const write = item => client.write("set_creative_slot", { slot, item });
  const snapshot = async () => (await click(client, view, -1, undefined, undefined, 1)).items[slot];
  await consoleCommand(server, `gamemode survival ${client.username}`);
  write(stack);
  assert.equal((await snapshot()).itemCount, 0, "Survival must not be able to set a creative slot");

  await consoleCommand(server, `gamemode creative ${client.username}`);
  write(stack);
  const accepted = await snapshot();
  assert.equal(accepted.itemId, item);
  assert.equal(accepted.itemCount, 7);
  assert.deepEqual(accepted.components.find(component => component.type === "custom_name")?.data, text);

  if (client.version !== "1.21.1") {
    const sync = once(client, "window_items", deadline());
    const warning = waitFor(client, "can’t be used with this server’s Minecraft version");
    write({ ...stack, itemCount: 64, components: [{ type: "custom_data", data:
      modern ? Buffer.from([10, 0]) : { type: "compound", value: {} } }] });
    const [[restored]] = await Promise.all([sync, warning]);
    assert.equal(restored.items[slot].itemCount, 7);
    assert.equal(restored.items[slot].itemId, item);
  }

  write(empty);
  assert.equal((await snapshot()).itemCount, 0);
  await consoleCommand(server, `gamemode survival ${client.username}`);
}

function networkString(value) {
  const content = Buffer.from(value);
  const header = Buffer.alloc(3);
  header[0] = 8;
  header.writeUInt16BE(content.length, 1);
  return Buffer.concat([header, content]);
}

module.exports = { click, observe, verifyChest, verifyCreative };
