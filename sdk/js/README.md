# JavaScript and TypeScript addons

Create a project folder under `addons/` beside `harness.toml`. Start Harness or type `reload` in the proxy console. Use `addons` to see loaded names. No proxy config entry or compilation step is required.

Harness loads one entry per folder. When multiple entries exist, it uses the first match in this order.

1. `addons/<addon>/src/index.ts`
2. `addons/<addon>/src/index.js`
3. `addons/<addon>/index.ts`
4. `addons/<addon>/index.js`

Use a lowercase directory name such as `welcome` or `join_messages`. The directory supplies the default addon name. `data` is reserved for persistent state. A failed reload keeps the previous command tree and active handlers.

Declare a web project with `@Addon({ web: { framework: "vite" } })` or `defineAddon`. See the [web hosting guide](../WEB.md) for development, production, SSR and custom entry modules.

The optional web bridge exposes `Events.WebRequest`, `WebCtx` and `ctx.ui.respond` for same-origin addon APIs. See [the bridge contract](../WEB.md#same-origin-addon-apis).

## Decorators

Generate an addon with `node tools/addons/create.cjs welcome <addons-directory>` or copy the [welcome example](examples/welcome). In TypeScript, enable `experimentalDecorators` and include [harness.d.ts](harness.d.ts). It references the [decorator types](decorators.d.ts) and [UI types](ui.d.ts). Harness compiles decorator syntax in JS and TS on both runtimes. Import any additional command or listener modules from your entry point.

```ts
import { Addon, Arg, Command, Run, Listener, EventHandler, Events } from "harness";
import type { CommandCtx, EventCtx } from "harness";

@Command("guide", { aliases: ["tips"], description: "help.guide" })
class Guide {
  @Arg("topic", { type: "word", optional: true, suggest: () => ["travel", "friends"] })
  topic?: string;

  @Run
  run(ctx: CommandCtx) {
    ctx.notify("info", "guide.topic", { topic: this.topic ?? ctx.server });
    return 1;
  }
}

@Listener
class Greeting {
  @EventHandler(Events.Joined)
  join(ctx: EventCtx) {
    ctx.sender.actionBar(ctx.lang("guide.greeting", { player: ctx.sender.name }));
  }
}

@Addon({ capabilities: ["events", "ui"] })
export default class GuideAddon {}
```

Place this file in `addons/guide/lang/en_us.json`.

```json
{
  "help.guide": "Show a topic from the network guide.",
  "guide.topic": "<gray>Topic</gray> <aqua><topic></aqua>",
  "guide.greeting": "<gray>Welcome,</gray> <aqua><player></aqua>"
}
```

### Command paths and listeners

`@Command("guide travel")` and `@Command("guide friends")` share the `guide` root. Add `permission` to any command path. The client tree, execution and /help use the same permission checks. Descriptions resolve against the addon's language file. A plain description also works. Aliases belong to root commands.

Harness creates a fresh command instance per invocation. Declare `@Arg` fields in positional order. Required arguments precede optional ones. `greedy` consumes the rest of the line. `int` and `integer` accept `min` and `max`. A `player` argument resolves to an object with an ID and, with the `network` capability, the visible player snapshot. `players` returns an array. `ctx.args` exposes these values by argument name.

A suggester receives the partial token and a read-only context. Return strings or `{value, tooltip}` objects, synchronously or asynchronously. A command can return an integer or an output object. Returning nothing counts as success. A listener instance lives until reload. Use `@EventHandler(Events.HttpResult, "profile")` to filter by request ID, or omit the second argument for all results.

### Context and UI

`ctx.sender` exposes the current player, permission checks, chat, titles, sounds, action bars and transfers. Use `ctx.lang` for a localized component and `ctx.notify` for feedback. `ctx.ui` exposes the full feedback API. Use `adventure.format` as a template tag to insert literal values into MiniMessage. Use `adventure.click`, `hover`, `text`, `join`, `translate` and `keybind` to compose components.

```ts
import { item, type CommandCtx } from "harness";

function openGuide(ctx: CommandCtx) {
  ctx.gui({ id: "guide", title: ctx.lang("help.guide"), rows: 1 })
    .slot(4, item("book").name(ctx.lang("help.guide")).glint().build(), click => {
      click.ui.close();
      click.sender.sendMessage(click.lang("guide.topic", { topic: click.server }));
    })
    .open();
}
```

Menu callbacks receive a fresh context for the click. The proxy validates the window, revision and slot. Use `fill`, `border` and `back` for layout and navigation. Keep the row count and title stable between pages. The proxy updates compatible chests in place, so the client keeps the same pointer position. Put changing labels in items or lore.

### Storage and services

With `storage`, use `ctx.store("player")`, `ctx.store("network")` or `ctx.store("server")`. Reads use the event snapshot. Writes commit together after the callback. Use `set`, `delete`, `increment` and `check` for atomic changes. Use `keys(prefix)` to list matching keys, `ctx.playerValue(id, key)` to read another player’s value and `ctx.strings[key]` to read a raw language entry. Use the returned context only during its callback.

Use `ctx.services.call(name, version, method, data, id)` and `ctx.services.reply(value)` with the `services` capability. Use `ctx.publish(topic, data)` for events. Add `provides`, `requires` and `subscriptions` to `@Addon`. Handle replies with `Events.ServiceReply` and topic messages with `Events.Channel`.

`ctx.http.get(endpoint, id)` and `ctx.http.post(endpoint, body, id)` use operator-defined endpoints and the `http` capability. Read the result through `Events.HttpResult`. The endpoint name is the default request ID. See the [network guide](../NETWORK.md) for endpoint configuration.

## Builder API

The proxy provides the `harness` module and global `harness` object. The [clock example](examples/clock) uses plain JavaScript. Use `.run(ctx => ...)` with a command context or `.executes((event, reply) => ...)` with the original callback signature.

Use `command("name").literal("subcommand")` to add branches. `requires("permission")` filters visibility and execution. `argument("amount", "integer", {min: 1, max: 5})` enforces limits. `suggests(event => ["one", "two"])` supplies custom completions. The handler returns an integer result and sends feedback separately. Event handlers can return an output object or use the feedback methods.

For a compact project, export a default object with `commands`, `events`, `capabilities` or `handle`. The [extension contract](../../crates/extension-host/README.md) lists events and capability checks. Declare `storage` and use `feedback.state(value)` for a single state record. Use `ctx.db(Model)` for independent records, indexes and references. See the [store guide](../STORE.md).

## Runtime selection

Standalone ES modules use V8 embedded in Harness. The Rust loader transforms TypeScript at load time. Static relative imports accept explicit extensions, extensionless names and directory indexes. Each project gets its own isolate and module cache. The embedded runtime supports local microtasks and promises. It limits an event to 150 ms and a project to 128 modules, 1 MiB per source file and 4 MiB total transformed source.

Projects with `package.json`, `node_modules`, or a static import of a Node builtin or package use Node's V8 runtime. Install Node.js 24 and put it on PATH or set `HARNESS_NODE` to its executable. Install dependencies from the addon directory using your package manager. For example, a project with a lockfile can run `npm ci` before proxy startup. Harness uses Node's package resolution for scoped dependencies, exports, CommonJS and builtins. Harness compiles local decorated modules before Node loads the project. Node handles ordinary TypeScript and dependencies. For CommonJS use `"type": "commonjs"` and `require("harness")`.

Node projects run in a managed process with the same privileges as the proxy. Use trusted code and dependencies. Modifying a project or its dependencies requires `reload`. Java and WebAssembly addons can run alongside these projects.
