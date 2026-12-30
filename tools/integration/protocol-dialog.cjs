const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { plain, waitFor, command } = require("./client.cjs");
const nbt = require("../../../loom/tools/stress/build/node_modules/prismarine-nbt");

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

async function verifyModern(client, version, count) {
  const dialog = await nativeDialog(client);
  const id = dialog.yes.action.id;
  assert.match(id, /^harness:submit\/[\da-f-]+$/);
  let reply = waitFor(client, "Bridge submitted: true");
  const payload = { type: "compound", value: { enabled: { type: "byte", value: 1 } } };
  client.write("custom_click_action", { id, nbt: payload });
  await reply;
  client.write("custom_click_action", { id, nbt: payload });

  const nextDialog = await nativeDialog(client);
  assert.notEqual(nextDialog.yes.action.id, id);
  client.write("custom_click_action", { id, nbt: payload });
  reply = waitFor(client, "Bridge cancelled");
  client.write("custom_click_action", { id: nextDialog.no.action.id });
  await reply;
  client.write("custom_click_action", { id: nextDialog.no.action.id });
  await command(client, "bridgecounts", `Bridge counts: ${count} submitted, ${count} cancelled`);
  console.log(`${version} native form submitted and cancelled exactly once`);
}

async function verifyLegacy(client) {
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
  client.write("chat_command", { command: "bridgedialog" });
  const { window, contents } = await slots;
  assert.match(plain(window.windowTitle), /Enabled/);
  const reply = waitFor(client, "Bridge submitted: true");
  client.write("window_click", {
    windowId: window.windowId,
    stateId: contents.stateId,
    slot: 0,
    mouseButton: 0,
    mode: 0,
    changedSlots: [],
    cursorItem: { itemCount: 0 },
  });
  await reply;
  console.log("1.21.1 used the existing form menu");
}

module.exports = { install, verifyModern, verifyLegacy };
