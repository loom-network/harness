# Harness network addons

The proxy loads addon projects from the `addons` directory beside its configuration. A JavaScript or TypeScript entry can be `index.js`, `index.ts`, `src/index.js` or `src/index.ts`. Relative modules run on the V8 host. Projects using Node dependencies use the Node host. Java addons use a JAR with a service provider and `META-INF/harness-addon.json`.

## Local development

Run `node tools/addons/create.cjs hello <addons-directory>` to scaffold a strict TypeScript project. Run `node tools/addons/check.cjs <addons-directory>` with TypeScript installed or point `HARNESS_TSC` to its compiler. Run `reload` in the proxy console to publish a new revision. `inspect` reports per-addon calls, failures, average and maximum handler latency.

Each addon declares its capabilities. Commands are registered in code. Command handlers return integer results, with chat, state and other requests sent through the feedback object.

```ts
import { command, defineAddon, registerLang } from "harness";

registerLang("en_us", { "welcome.greeting": "<gray>Welcome,</gray> <aqua><player></aqua>" });
command("welcome").executes((event, ui) => {
  ui.notify("success", "welcome.greeting", { player: event.name });
  return 1;
});

export default defineAddon({ capabilities: ["ui"] });
```

The Java equivalent uses `Response.mini(template, placeholders)`. A plain string stays literal. Placeholders are inserted as literal components. Available MiniMessage formatting includes colors, decorations, gradients, rainbow, fonts, keybinds, translations, hover text and click actions.

## Command help

Open `/help` to browse commands from the current Minecraft server, proxy and addons. Use `/help game`, `/help proxy`, `/help addons` or search by a command or addon name. Select a command, then a usage. Click the resulting chat line to fill the input with its literal prefix. Commands requiring arguments leave space for the next value.

JS and TS addons can set the help description with `@Command("welcome", {description: "help.welcome"})` or `command("welcome").describe("help.welcome")`. Place the key in the addon language file. See the [decorator guide](js/README.md).

## Language files

Each locale is a UTF-8 JSON object with lowercase keys. For the example above, put this in `addons/welcome/lang/es_es.json`.

```json
{
  "welcome.greeting": "<gray>Bienvenido,</gray> <aqua><player></aqua>"
}
```

The client locale selects the exact file, then the language alone, then `en_us` for each missing key. A missing entry displays its key. Run `reload` after editing files. Operators can add keys or override defaults in `lang/en_us.json` beside the proxy configuration and `addons/lang/welcome/en_us.json` for the welcome addon. Addon entries take precedence over core keys within that addon. Use namespaced keys.

JS and TS addons can supply defaults with `registerLang` during setup or `defineAddon({ lang: { en_us: {...} } })`. Use `ui.lang(key, values)` for a menu label, tooltip or message. Outside a callback with a feedback object, use `lang(event, key, values)`. The raw template is available as `event.lang[key]`. MiniMessage placeholders are literal, including chat input.

Java addons can override `Addon.languages()` to return a locale-to-entries map or include `lang/en_us.json` in the JAR. Use `event.lang("welcome.greeting", Map.of("player", event.name()))` and `response.feedback("success", text)`.

Feedback supports `info`, `success`, `warning`, `error` and `progress`. Progress appears in the action bar. Repeating the same feedback within three seconds also uses the action bar. Use `ui.chat` for persistent content such as announcements. Login and disconnect strings use plain text.

## UI

Use `ui.menu` for a one-to-six-row menu. Buttons bind an action to a display item. The proxy validates window IDs and revisions and handles item changes locally. The `menu_click` event carries the clicked slot, action, click type and button. Use a stable menu ID and title for live slot changes. See [the selector](../extensions/network-selector/src/index.ts).

`ui.form` supports text, anvil, toggle, choice, dropdown, clickable, number, slider, sign and book fields. On Loom, sign fields open an editor and book fields show a temporary writable book in the selected hotbar slot. Right-click to edit it. Players can also reply in chat or type `cancel`. Loom validates private chat replies without broadcasting them. Set `return_to_menu` for restoration after submission and `resume_on_switch` to preserve completed fields during transfers. `form_submit` and `form_cancel` carry the submission object. Conditional fields can refer to preceding values. The public proxy speaks protocol 767. The protocol crate also contains a standalone 771 dialog codec.

Use `ui.display` with text, item or block content and an optional hitbox. `display_click` reports the display ID and action. The display must be within six blocks. `ui.sidebar` supports 15 lines. The `team` effect supplies nameplate prefixes, suffixes and colors. Other effects include action bars, titles, sounds, particles, tab headers and boss bars.

## Assets and packs

Put resources below `assets/<namespace>` in each project. Run `harness <configuration> pack <destination>` to build a deterministic versioned ZIP. The command prints its UUID, SHA-1, SHA-256 and local file path. Publish the ZIP at the URL supplied to `ui.pack`. The `pack_status` callback receives a UUID and result. Use `ui.removePack` for selective removal.

```ts
ui.map({id: 1000000000, qr: "https://example.org"});
ui.menu({id:"gallery", title:"Gallery", rows:1, buttons:[
  {slot:0, item:{material:"filled_map", map_id:1000000000}, disabled:true}
]});
```

For a loopback proxy, `ui.pack` accepts an optional ZIP from the addon assets directory. Use `url: "asset:gallery.zip"` and `sha1: ""` to serve the pack locally with a computed digest. For remote players, use a hosted URL and its digest.

Minecraft renders filled maps as item icons in chest slots. For gallery previews, install a resource pack with a `filled_map` model override for each preview and assign the matching `model` value to the item alongside `map_id`. The Showcase addon includes a working example.

Map source files are relative to the addon's assets directory. Use `asset` for PNG, JPEG or WebP. Grid tiles use consecutive IDs in row-major order. IDs range from 1000000000 to 2000000000. A player can have 64 virtual maps. Reusing an ID sends the changed rectangle.

## Network

The `network` capability exposes `event.network` with players, settings, servers, aliases, groups, and modes. Eligibility is calculated for the requesting player. `ui.route` requests a transfer. Use `switched` and `transfer_failed` to track the outcome.

Broadcasts require `network` and `ui`. Filter by players, current server, group, party, region and permission. The optional receipt reports queued recipients. In cluster mode the coordinator also relays effects to remote sessions on heartbeat. Social provides a visibility and party filter when installed. Regions refer to the admission region.

```ts
ui.broadcast({group:"network", permission:"staff"},
  {type:"chat", text:mm("<yellow>Maintenance soon</yellow>")}, event.event_id);
```

## Game permissions

Harness checks the active Loom admission on join, after a switch, on each command and suggestion, and once per second. Minecraft operators can use every proxy and addon command. A Fabric mod can supply additional named grants by registering a `dev.loom.fabric.HarnessPermissions` implementation under the `harness_permissions` entrypoint. Its callback runs on the server thread.

Use `ctx.sender.hasPermission(name)` in JS or TypeScript and `event.hasPermission(name)` in Java. Operators receive the `*` marker and all permissions declared on command nodes. The proxy refreshes the visible tree and emits `permissions_changed` on changes. A failed control lookup clears the grants. An older backend without the permissions capability provides only public access.

A server with a configured `permission` accepts a player with that grant on their active server or an operator on the destination. The destination operator list is available before login. Each transfer replaces the command permissions with the new server's result.

## Services, storage and configuration

Use `services` to declare `provides`, `requires` and `subscriptions`. The host checks required versions before activation. `ui.call` requests a service operation, `ui.reply` responds, and the original caller receives `service_reply`. `ui.publish` sends a topic to subscribed addons and can restrict it to one recipient. The `channel` event carries the sender and payload.

The [store](STORE.md) gives each addon a private namespace in the configured database. A single callback can batch scoped mutations with `ui.transaction`. Scope names are `player`, `server` and `network`. Use `ui.get` for the current value. TTLs use seconds. A failed check or counter limit rejects the entire batch. Existing raw state remains available through `event.state` and `ui.state`. See [accounts](../extensions/economy/src/accounts.ts).

`settings` declares a version, defaults, optional key renames for each preceding version and named environment overrides. The operator file is `addons/config/<name>.json`. Include its version at the top level. The effective settings are available as `event.config`. The timers capability provides per-session delays and repeat intervals in milliseconds. A new timer with the same ID replaces the previous one. Disconnect and reload clear timers.

The optional Node adapters in `js/providers/storage.js` expose namespaced get, set and delete with TTLs. Use the SQLite adapter with a path or pass a connected database client or pool to the PostgreSQL, MySQL, Redis or MongoDB adapter. These drivers run independently of the proxy transaction.

## Loom and external services

The `loom` capability enables `ui.world(id, operation)` on the active backend. The world bridge checks the admission and runs on the Minecraft server thread. Operations include snapshot, inventory, nearby entities, block below and same-dimension teleport. See [waypoints](../extensions/waypoints/index.ts).

The `http` capability allows named endpoints scoped to an addon. A GET accepts no body. An endpoint with `post = true` accepts a JSON body. The callback is `http_result`. The host uses a two-second deadline and disables redirects.

```toml
[endpoints.notifications]
addon = "example"
url = "https://example.org/webhook"
post = true
```

## Optional packages

Copy the individual project to the proxy's addon folder. The Java social package is built with Gradle and installed as a JAR.

| Package | Commands |
| --- | --- |
| network-selector | /network, /network search |
| announcements | /announce all, /announce server, /announce group |
| global-chat | /global, /staffchat, /networkmute, /networkunmute |
| matchmaking | /queue join, /queue ready, /queue leave |
| economy | /balance, /pay, /reward, /shop, /mail, /auction |
| waypoints | /home, /sethome, /delhome, /warp, /setwarp, /delwarp |
| quests | /quests, /explorers |
| ranks | /rank, /rank set |
| social | /social, /friend, /party, /msg, /privacy |
