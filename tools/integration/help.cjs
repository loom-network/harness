const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const assert = require("node:assert/strict");
const { connect, waitFor, plain } = require("./client.cjs");

const next = (client, name) =>
  once(client, name, { signal: AbortSignal.timeout(10000) }).then(([packet]) => packet);

function click(client, window, slot) {
  client.write("window_click", {
    windowId: window.windowId,
    stateId: window.stateId,
    slot,
    mouseButton: 0,
    mode: 0,
    changedSlots: [],
    cursorItem: { itemCount: 0 },
  });
}

async function open(client, action) {
  const opening = next(client, "open_window");
  opening.catch(() => {});
  let contents = next(client, "window_items");
  contents.catch(() => {});
  action();
  const { windowId, windowTitle } = await opening;
  assert.match(plain(windowTitle), /Commands/);
  for (;;) {
    const window = await contents;
    if (window.windowId === windowId) return window;
    contents = next(client, "window_items");
  }
}

function label(item) {
  return plain(item.components?.find((c) => c.type === "custom_name")?.data);
}

async function run() {
  const dir = fs.mkdtempSync("build/help-");
  const file = dir + "/harness.toml";
  fs.writeFileSync(file, fs.readFileSync("build/fixture.toml", "utf8").replace("25600", "25603"));
  fs.mkdirSync(dir + "/addons/guide", { recursive: true });
  fs.writeFileSync(
    dir + "/addons/guide/index.ts",
    `
    import {command, defineAddon} from "harness";
    command("guide").literal("find").argument("name", "word").executes(() => 1);
    command("guideadmin").requires("admin").executes(() => 1);
    export default defineAddon({});
  `,
  );
  const proxy = spawn(process.env.HARNESS_TEST_EXE || "target/debug/harness.exe", [file], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  let client;
  try {
    await new Promise((resolve) => setTimeout(resolve, 1300));
    client = connect("HelpTester", "survival.test", 25603);
    const tree = next(client, "declare_commands");
    tree.catch(() => {});
    await waitFor(client, "Connected to survival");
    console.log("Joined, waiting for commands");
    const packet = await tree;
    const roots = packet.nodes[packet.rootIndex].children.map(
      (i) => packet.nodes[i].extraNodeData.name,
    );
    assert.ok(roots.includes("help") && roots.includes("guide") && !roots.includes("guideadmin"));
    const query = (text) => open(client, () => client.write("chat_command", { command: text }));
    console.log("Testing /help addons");
    const addons = await query("help addons");
    assert.equal(label(addons.items[10]), "/guide");
    assert.equal(addons.items[11].itemCount, 0);
    console.log("Testing command details");
    const details = new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("Missing usage button")), 9000);
      function receive(packet) {
        if (packet.windowId !== addons.windowId || packet.slot !== 10) return;
        client.off("set_slot", receive);
        clearTimeout(timer);
        resolve(packet);
      }
      client.on("set_slot", receive);
    });
    click(client, addons, 10);
    const detail = await details;
    assert.equal(label(detail.item), "/guide find <name>");
    const reply = next(client, "system_chat");
    click(client, detail, 10);
    const message = JSON.stringify((await reply).content);
    assert.match(message, /suggest_command/);
    assert.match(message, /\/guide find /);
    console.log("Testing categories");
    const proxyMenu = await query("help proxy");
    assert.ok(proxyMenu.items.map(label).includes("/server"));
    client.write("close_window", { windowId: proxyMenu.windowId });
    const game = await query("help game");
    assert.ok(game.items.slice(10, 17).some((item) => roots.includes(label(item).slice(1))));
    client.write("close_window", { windowId: game.windowId });
    const empty = await query("help guideadmin");
    assert.equal(label(empty.items[22]), "No matching commands");
    console.log(
      "Help categories, backend entries, protected commands, search and click suggestions passed",
    );
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
