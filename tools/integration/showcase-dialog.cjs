const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const { plain, waitFor } = require("./client.cjs");
const { clickSlot, dialogAction, waitForMenu } = require("./protocol-dialog.cjs");

const gallerySlot = 30;
const summary = "Preview ready Moonrise · Brightness 4 of 5 · Stars on";
const caption = "Caption After dark";
const cancelled = "Exhibit preview closed";

function installShowcase(root) {
  fs.cpSync("extensions/showcase", path.join(root, "addons", "showcase"), { recursive: true });
}

function close(client, grid) {
  client.write("close_window", { windowId: grid.window.windowId });
}

async function gallery(client) {
  const grid = waitForMenu(client, /Showcase/);
  client.write("chat_command", { command: "showcase" });
  return grid;
}

async function native(client, open) {
  const incoming = once(client, "show_dialog", { signal: AbortSignal.timeout(12000) });
  open();
  const [packet] = await incoming;
  const dialog = nbt.simplify(packet.dialog.data);
  assert.equal(plain(dialog.title), "Exhibit preview");
  assert.equal(dialog.type, "minecraft:confirmation");
  assert.deepEqual(dialog.inputs.map(({ key, type }) => [key, type]), [
    ["stars", "minecraft:boolean"],
    ["exhibit", "minecraft:single_option"],
    ["brightness", "minecraft:number_range"],
    ["note", "minecraft:text"],
  ]);
  assert.deepEqual(dialog.inputs[1].options, ["Moonlake", "Moonrise", "Panorama"]);
  const { start, end, initial, step } = dialog.inputs[2];
  assert.deepEqual([start, end, initial, step], [1, 5, 1, 1]);
  return dialog;
}

async function verifyNativeShowcase(client, version, label = version) {
  const home = await gallery(client);
  const dialog = await native(client, () => clickSlot(client, version, home, gallerySlot));
  const named = nbt.writeUncompressed(nbt.comp({
    note: nbt.string("After dark"),
    brightness: nbt.float(4),
    exhibit: nbt.string("Moonrise"),
    stars: nbt.byte(1),
  }));
  const payload = Buffer.concat([named.subarray(0, 1), named.subarray(3)]);
  const submitted = waitFor(client, summary);
  const note = waitFor(client, caption);
  const restored = waitForMenu(client, /Showcase/);
  const id = dialog.yes.action.id;
  dialogAction(client, version, id, payload);
  dialogAction(client, version, id, payload);
  const [grid] = await Promise.all([restored, submitted, note]);
  close(client, grid);

  const second = await native(client, () => client.write("chat_command", { command: "showcase dialogs" }));
  assert.notEqual(second.yes.action.id, id);
  dialogAction(client, version, id, payload);
  const ended = waitFor(client, cancelled);
  dialogAction(client, version, second.no.action.id);
  await ended;
  console.log(`${label} submitted the Showcase dialog, returned to the gallery, and cancelled from the command`);
}

async function verifyLegacyShowcase(client, version) {
  const home = await gallery(client);
  const toggle = waitForMenu(client, /Show stars\?/);
  clickSlot(client, version, home, gallerySlot);
  const toggleGrid = await toggle;
  const exhibit = waitForMenu(client, /Choose an exhibit/);
  clickSlot(client, version, toggleGrid, 0);
  const exhibitGrid = await exhibit;
  const brightness = waitFor(client, "Set brightness from 1 to 5");
  clickSlot(client, version, exhibitGrid, 1);
  await brightness;
  const prompt = waitFor(client, "Add a short caption");
  client.chat("4");
  await prompt;
  const submitted = waitFor(client, summary);
  const note = waitFor(client, caption);
  const restored = waitForMenu(client, /Showcase/);
  client.chat("After dark");
  const [grid] = await Promise.all([restored, submitted, note]);

  const second = waitForMenu(client, /Show stars\?/);
  clickSlot(client, version, grid, gallerySlot);
  const screen = await second;
  const ended = waitFor(client, cancelled);
  const returned = waitForMenu(client, /Showcase/);
  close(client, screen);
  const [back] = await Promise.all([returned, ended]);
  close(client, back);
  console.log(`${version} submitted and cancelled the Showcase fallback and returned to the gallery`);
}

module.exports = { installShowcase, verifyNativeShowcase, verifyLegacyShowcase };
