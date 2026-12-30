const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { plain, waitFor, command } = require("./client.cjs");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");
const minecraftData = require("../../../loom/tools/stress/build/node_modules/minecraft-data");

const next = (client, event) =>
  once(client, event, { signal: AbortSignal.timeout(12000) }).then(([packet]) => packet);

function install(root) {
  const folder = path.join(root, "addons", "bridge-dialog");
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(path.join(folder, "index.ts"), `
    import { Addon, Command, EventHandler, Events, Listener, Run } from "harness";
    let submitted = 0;
    let cancelled = 0;

    @Command("bridgedialog")
    class Dialog {
      @Run
      run(ctx) {
        ctx.ui.form({
          id: "bridge_dialog",
          title: "Bridge dialog",
          fields: [{ name: "enabled", label: "Enabled", input: { type: "toggle" } }],
        });
        return 1;
      }
    }

    @Command("bridgecounts")
    class Counts {
      @Run
      run(ctx) {
        ctx.ui.message("Bridge counts: " + submitted + " submitted, " + cancelled + " cancelled");
        return 1;
      }
    }

    @Command("bridgemenu")
    class Menu {
      @Run
      run(ctx) {
        ctx.gui({ id: "bridge_menu", title: "Bridge menu", rows: 1 })
          .slot(0, { material: "trial_key", name: "Confirm" },
            click => click.ui.message("Bridge menu clicked"))
          .open();
        return 1;
      }
    }

    @Listener
    class Results {
      @EventHandler(Events.FormSubmit)
      submit(ctx) {
        if (ctx.interaction?.submission?.id !== "bridge_dialog") return;
        submitted++;
        ctx.ui.message("Bridge submitted: " + ctx.interaction.submission.values.enabled);
      }

      @EventHandler(Events.FormCancel)
      cancel(ctx) {
        if (ctx.interaction?.submission?.id !== "bridge_dialog") return;
        cancelled++;
        ctx.ui.message("Bridge cancelled");
      }
    }

    @Addon({ capabilities: ["events", "messages", "ui"] })
    export default class BridgeDialog {}
  `);
}

async function nativeDialog(client) {
  const incoming = next(client, "show_dialog");
  client.write("chat_command", { command: "bridgedialog" });
  const packet = await incoming;
  const data = nbt.simplify(packet.dialog.data);
  assert.equal(data.title, "Bridge dialog");
  assert.equal(data.type, "minecraft:confirmation");
  return data;
}

function dialogAction(client, version, id, payload = Buffer.from([0])) {
  const key = Buffer.from(id);
  assert.ok(key.length < 128 && payload.length < 128);
  const mappings = minecraftData(version).protocol.play.toServer.types.packet[1][0].type[1].mappings;
  const entry = Object.entries(mappings).find(([, name]) => name === "custom_click_action");
  const packetId = Number(entry?.[0]);
  assert.ok(packetId >= 0 && packetId < 128);
  client.writeRaw(Buffer.concat([Buffer.from([packetId, key.length]), key,
    Buffer.from([payload.length]), payload]));
}

async function verifyModern(client, version, count, label = version) {
  const dialog = await nativeDialog(client);
  const id = dialog.yes.action.id;
  assert.match(id, /^harness:submit\/[\da-f-]+$/);
  let reply = waitFor(client, "Bridge submitted: true");
  const payload = Buffer.concat([Buffer.from([10, 1, 0, 7]), Buffer.from("enabled"),
    Buffer.from([1, 0])]);
  dialogAction(client, version, id, payload);
  await reply;
  dialogAction(client, version, id, payload);

  const nextDialog = await nativeDialog(client);
  assert.notEqual(nextDialog.yes.action.id, id);
  dialogAction(client, version, id, payload);
  reply = waitFor(client, "Bridge cancelled");
  dialogAction(client, version, nextDialog.no.action.id);
  await reply;
  dialogAction(client, version, nextDialog.no.action.id);
  await command(client, "bridgecounts", `Bridge counts: ${count} submitted, ${count} cancelled`);
  console.log(`${label} native form submitted and cancelled exactly once`);
}

async function openMenu(client, command, title) {
  const slots = new Promise((resolve, reject) => {
    let window;
    const timeout = setTimeout(() => finish(new Error("Missing legacy dialog menu")), 12000);
    function finish(error, packet) {
      clearTimeout(timeout);
      client.off("open_window", opened);
      client.off("window_items", contents);
      if (error) reject(error);
      else resolve({ window, contents: packet });
    }
    function opened(packet) {
      window = packet;
    }
    function contents(packet) {
      if (window?.windowId === packet.windowId) finish(undefined, packet);
    }
    client.on("open_window", opened);
    client.on("window_items", contents);
  });
  client.write("chat_command", { command });
  const { window, contents } = await slots;
  assert.match(plain(window.windowTitle), title);
  return { window, contents };
}

const fullItemClicks = new Set(["1.21.1", "1.21.2", "1.21.3", "1.21.4"]);

async function verifyVirtualMenu(client, version, key = minecraftData(version).itemsByName.trial_key.id) {
  const { window, contents } = await openMenu(client, "bridgemenu", /Bridge menu/);
  assert.equal(contents.items[0].itemId, key);
  const reply = waitFor(client, "Bridge menu clicked");
  client.write("window_click", {
    windowId: window.windowId,
    stateId: contents.stateId,
    slot: 0,
    mouseButton: 0,
    mode: 0,
    changedSlots: [],
    ...(fullItemClicks.has(version) ? { cursorItem: { itemCount: 0 } } : {}),
  });
  await reply;
  console.log(`${version} clicked a Harness menu with the correct item registry ID`);
}

async function verifyLegacy(client, version) {
  const { window, contents } = await openMenu(client, "bridgedialog", /Enabled/);
  const reply = waitFor(client, "Bridge submitted: true");
  client.write("window_click", {
    windowId: window.windowId,
    stateId: contents.stateId,
    slot: 0,
    mouseButton: 0,
    mode: 0,
    changedSlots: [],
    ...(fullItemClicks.has(version) ? { cursorItem: { itemCount: 0 } } : {}),
  });
  await reply;
  console.log(`${version} used the existing form menu`);
}

module.exports = { install, verifyModern, verifyLegacy, verifyVirtualMenu };
