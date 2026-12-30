const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const assert = require("node:assert/strict");
const { connect, command, waitFor, delay, plain } = require("./client.cjs");
const { click } = require("./menu.cjs");
const data = require("../../../loom/tools/stress/build/node_modules/minecraft-data")("1.21.1");

const dir = fs.mkdtempSync("build/showcase-");
const file = dir + "/harness.toml";
const next = (client, event) =>
  once(client, event, { signal: AbortSignal.timeout(10000) }).then(
    ([packet]) => packet,
    (error) => {
      throw new Error(`Missing ${event}`, { cause: error });
    },
  );

async function open(client, command) {
  const grid = next(client, "window_items");
  client.write("chat_command", { command });
  const window = await grid;
  assert.ok(window.windowId >= 101);
  await delay(200);
  return window;
}

function close(client, window) {
  client.write("close_window", { windowId: window.windowId });
}

async function page(client, window, slot, material) {
  const id = data.itemsByName[material].id;
  const target = material === "diamond_sword" ? 4 : 10;
  let opened = false;
  const reopened = () => {
    opened = true;
  };
  client.on("open_window", reopened);
  const nextPage = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Missing slot " + material)), 8000);
    function receive(packet) {
      if (
        packet.windowId !== window.windowId ||
        packet.slot !== target ||
        (target === 10 && packet.item.itemId !== id)
      )
        return;
      clearTimeout(timer);
      client.off("set_slot", receive);
      resolve(packet);
    }
    client.on("set_slot", receive);
  });
  click(client, window, slot);
  const result = await nextPage;
  client.off("open_window", reopened);
  assert.equal(opened, false);
  await delay(250);
  return result;
}

async function menus(client) {
  const home = await open(client, "showcase");
  assert.equal(home.items[10].itemId, data.itemsByName.diamond_sword.id);
  assert.equal(home.items[16].itemId, data.itemsByName.armor_stand.id);
  const items = await page(client, home, 10, "diamond_sword");
  const favorite = waitFor(client, "Favorite saved");
  click(client, items, 10);
  await favorite;
  await delay(250);
  const forms = await page(client, items, 36, "diamond_sword");
  const editors = await page(client, forms, 12, "written_book");
  const prompt = waitFor(client, "Reply in chat");
  click(client, editors, 19);
  await prompt;
  const saved = waitFor(client, "Saved");
  const restored = next(client, "window_items");
  client.chat("Moonrise");
  await saved;
  close(client, await restored);
}

async function guestbook(client) {
  const privateChat = [];
  const receive = (packet) => privateChat.push(packet.plainMessage);
  client.on("player_chat", receive);
  const forms = await open(client, "showcase forms");
  const sign = next(client, "open_sign_entity");
  click(client, forms, 14);
  const editor = await sign;
  const saved = waitFor(client, "PrivateSign");
  const restored = next(client, "window_items");
  client.write("update_sign", { ...editor, text1: "PrivateSign", text2: "", text3: "", text4: "" });
  await saved;
  const signMenu = await restored;
  const book = next(client, "set_slot");
  click(client, signMenu, 16);
  const slot = await book;
  assert.equal(slot.item.itemId, data.itemsByName.writable_book.id);
  const written = waitFor(client, "PrivateBook");
  const menu = next(client, "open_window");
  client.write("edit_book", { hand: slot.slot, pages: ["PrivateBook"], title: undefined });
  await written;
  close(client, await menu);
  await delay(250);
  const prompt = await open(client, "showcase forms");
  const typed = next(client, "open_sign_entity");
  click(client, prompt, 14);
  await typed;
  const reply = waitFor(client, "Moonrise");
  const form = next(client, "window_items");
  client.chat("Moonrise");
  await reply;
  const cancelling = await form;
  await delay(250);
  const editorOpen = next(client, "open_sign_entity");
  click(client, cancelling, 14);
  await editorOpen;
  const closed = waitFor(client, "Form closed");
  const returned = next(client, "window_items");
  client.chat("cancel");
  await closed;
  close(client, await returned);
  const publicChat = next(client, "player_chat");
  client.chat("Public chat after form");
  assert.equal((await publicChat).plainMessage, "Public chat after form");
  assert.deepEqual(privateChat, ["Public chat after form"]);
  client.off("player_chat", receive);
}

async function gallery(client) {
  const map = next(client, "map");
  const offer = next(client, "add_resource_pack");
  const grid = await open(client, "showcase maps");
  const packet = await map;
  assert.ok(packet.data?.length > 0);
  const pack = await offer;
  const zip = Buffer.from(await (await fetch(pack.url)).arrayBuffer());
  assert.equal(require("node:crypto").createHash("sha1").update(zip).digest("hex"), pack.hash);
  assert.deepEqual(zip, fs.readFileSync("extensions/showcase/assets/gallery.zip"));
  assert.ok(
    grid.items[10].components.some(
      (component) => component.type === "custom_model_data" && component.data === 913400,
    ),
  );
  assert.equal(grid.items[10].itemId, data.itemsByName.filled_map.id);
  assert.ok(grid.items[10].components.some((component) => component.type === "map_id"));
  const tiles = [];
  const receive = (packet) => tiles.push(packet);
  client.on("map", receive);
  await delay(250);
  click(client, grid, 16);
  const deadline = Date.now() + 10000;
  while (tiles.length < 4 && Date.now() < deadline) await delay(50);
  assert.equal(tiles.length, 4);
  client.off("map", receive);
  close(client, grid);
}

async function visuals(client) {
  const names = [
    "set_title_text",
    "action_bar",
    "playerlist_header",
    "boss_bar",
    "scoreboard_display_objective",
  ];
  const packets = names.map((name) => next(client, name));
  client.write("chat_command", { command: "showcase hud" });
  await Promise.all(packets);
  const entities = [];
  const spawn = (packet) => {
    if (packet.entityId >= 1500000000) entities.push(packet);
  };
  client.on("spawn_entity", spawn);
  await command(client, "showcase scene", "Look south");
  await delay(300);
  client.off("spawn_entity", spawn);
  assert.ok(entities.length >= 7);
  const target = entities.find((packet) => packet.type === data.entitiesByName.interaction.id);
  assert.ok(target);
  client.write("position", { x: target.x, y: target.y, z: target.z, onGround: true });
  const notice = waitFor(client, "right click");
  client.write("use_entity", { target: target.entityId, mouse: 0, hand: 0, sneaking: false });
  await notice;
  await command(client, "showcase clear", "Showcase closed");
}

async function network(client) {
  const window = await open(client, "showcase network");
  for (const [slot, text] of [
    [10, "TPS"],
    [14, "Queued for"],
    [16, "Service reply"],
    [19, "Channel message"],
  ]) {
    const result = waitFor(client, text);
    click(client, window, slot);
    await result;
    await delay(250);
  }
  close(client, window);
  const world = await open(client, "showcase world");
  const result = waitFor(client, "minecraft:overworld");
  click(client, world, 10);
  await result;
  close(client, world);
}

async function run() {
  fs.writeFileSync(file, fs.readFileSync("build/fixture.toml", "utf8").replace("25600", "25603"));
  fs.cpSync("extensions/showcase", dir + "/addons/showcase", { recursive: true });
  const proxy = spawn(process.env.HARNESS_TEST_EXE || "target/release/harness.exe", [file], {
    stdio: ["pipe", "ignore", "pipe"],
  });
  proxy.stderr.on("data", (data) => console.error(data.toString()));
  let client;
  try {
    await next(proxy.stderr, "data");
    await delay(1200);
    client = connect("Exhibit", "hub.test", 25603);
    await waitFor(client, "Connected to hub");
    await menus(client);
    console.log("Menu navigation and chat input passed");
    await guestbook(client);
    console.log("Private guestbook and public chat passed");
    await gallery(client);
    console.log("Map packets, thumbnail pack and mosaic passed");
    await visuals(client);
    await network(client);
    client.end();
    await delay(1200);
    client = connect("Exhibit", "hub.test", 25603);
    await waitFor(client, "Connected to hub");
    const profileMenu = await open(client, "showcase items");
    const favorite = waitFor(client, "Moonrise");
    click(client, profileMenu, 21);
    await favorite;
    close(client, profileMenu);
    const rows = require("./database.cjs").records(dir, "showcase");
    const profile = rows["document/visitors/" + client.uuid].value;
    assert.equal(profile.favoriteId, "blade");
    assert.equal(profile.favorite, undefined);
    assert.equal(profile.signature, "Moonrise");
    console.log("Showcase menus, items, form, maps, scene, HUD, services and persistence passed");
  } finally {
    client?.end();
    proxy.stdin.write("stop\n");
    proxy.stdin.end();
    if (proxy.exitCode === null) await next(proxy, "exit");
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
