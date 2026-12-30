const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const assert = require("node:assert/strict");
const { connect, waitFor, command, plain } = require("./client.cjs");

const dir = fs.mkdtempSync("build/decorators-");
const file = dir + "/harness.toml";
const next = (client, event) =>
  once(client, event, { signal: AbortSignal.timeout(12000) }).then(([packet]) => packet);

function project(name, entry, source) {
  const root = dir + "/addons/" + name;
  fs.mkdirSync(root, { recursive: true });
  fs.writeFileSync(root + "/" + entry, source);
}

function projects() {
  fs.writeFileSync(file, fs.readFileSync("build/fixture.toml", "utf8").replace("25600", "25603"));
  project(
    "node",
    "index.ts",
    `
    import {basename} from "node:path";
    import {Command, Run} from "harness";
    @Command("nodecheck")
    class Test {
      @Run run(ctx) {
        ctx.ui.notice(basename("/players/" + ctx.name));
        return 1;
      }
    }
  `,
  );
  project(
    "local",
    "index.js",
    `
    import {Addon, Command, Arg, Run, EventHandler, Listener, Events, adventure, item} from 'harness';
    @Listener
    class Joins {
      count = 0;
      @EventHandler(Events.Joined)
      join(ctx) { this.count++; }
      @EventHandler(Events.Switched)
      switched(ctx) { ctx.sender.sendMessage("Joins " + this.count); }
    }
    @Command("guide", {aliases: ["guidealias"], description: "help.guide"})
    class Root {
      @Run run(ctx) {
        ctx.gui({id:"guide", title:ctx.lang("help.guide"), rows:1})
          .slot(4,item("book").name(ctx.lang("help.guide")).build(), click => {
            click.ui.close();
            click.notify("success","guide.clicked",{name:click.sender.name});
          }).open();
        return 1;
      }
    }
    @Command("guide test")
    class Test {
      @Arg("target", {type:"player"}) target;
      @Arg("count", {type:"int", min:1, max:3, optional:true}) count;
      @Run async run(ctx) {
        const store = ctx.store("player");
        const count = this.count ?? 1;
        const value = store.get("visits", 0) + count;
        store.increment("visits", count);
        ctx.sender.sendMessage(adventure.format\`<green>\${this.target.name} \${value}</green>\`);
        return 1;
      }
    }
    @Command("guide hidden", {permission:"guide.admin"})
    class Hidden { @Run run() { return 1; } }
    @Command("guide find")
    class Find {
      @Arg("word",{type:"word", suggest: async (partial, ctx) =>
        [{value:partial + "x",tooltip:ctx.lang("help.guide")}]}) word;
      @Run run(ctx) { ctx.sender.sendMessage(this.word); return 1; }
    }
    @Addon({capabilities:["events","storage","network","ui"], lang:{en_us:{
      "help.guide":"Guide menu", "guide.clicked":"Welcome <name>"
    }}})
    export default class Local {}
  `,
  );
}

async function run() {
  projects();
  const proxy = spawn("target/debug/harness.exe", [file], { stdio: ["pipe", "pipe", "pipe"] });
  proxy.stderr.on("data", (data) => console.error(data.toString()));
  let client;
  try {
    await next(proxy.stderr, "data");
    await new Promise((resolve) => setTimeout(resolve, 1200));
    client = connect("DecorTest", "hub.test", 25603);
    await waitFor(client, "Connected to hub");
    await command(client, "nodecheck", "DecorTest");
    await command(client, "guide test DecorTest 2", "DecorTest 2");
    await command(client, "guide test DecorTest", "DecorTest 3");
    await command(client, "guide hidden", "permission");
    const suggestions = next(client, "tab_complete");
    client.write("tab_complete", { transactionId: 42, text: "/guide find ab" });
    const [suggestion] = (await suggestions).matches;
    assert.equal(suggestion.match, "abx");
    assert.equal(plain(suggestion.tooltip), "Guide menu");
    const window = next(client, "window_items");
    client.write("chat_command", { command: "guidealias" });
    const menu = await window;
    const clicked = waitFor(client, "Welcome DecorTest");
    client.write("window_click", {
      windowId: menu.windowId,
      stateId: menu.stateId,
      slot: 4,
      mouseButton: 0,
      mode: 0,
      changedSlots: [],
      cursorItem: { itemCount: 0 },
    });
    await clicked;
    await command(client, "server survival", "Joins 1");
    console.log(
      "JS and Node TS decorators, permissions, tooltips, storage, lifecycle and GUI passed",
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
