# Hosting an addon web app

Harness starts an app when its addon declares `web` and the operator assigns it a port.
The app has a dedicated HTTP origin on `127.0.0.1`. The proxy handles streaming requests,
responses and WebSocket upgrades. It owns the listener and manages the framework process.
Use `localhost` or `127.0.0.1` with the assigned port.

## Vite

Put the web project in `addons/gallery/web` beside the addon entry. Install dependencies
in that project with your package manager. Harness uses your local framework packages
and configuration. The Node executable comes from `HARNESS_NODE` or PATH. Use a version
supported by your framework. The integration test uses Node 24.

```ts
// addons/gallery/src/index.ts
import { Addon } from "harness";

@Addon({
  name: "gallery",
  web: { framework: "vite", root: "web", spa: true },
})
export default class Gallery {}
```

```toml
# harness.toml
[web]
development = true

[web.apps.gallery]
port = 3100
```

Start Harness and visit `http://127.0.0.1:3100/`. Vite reads your `vite.config.*`,
transforms the project and applies HMR as you edit. Use the project's normal
`index.html` and module entry. React, Vue, Svelte and other Vite plugins are configured
in your project.

Set `development = false` and run `reload` in the console. Harness runs the production
build, reads the output from `dist` and serves it directly from Rust. Set `output` in the
declaration to use another build directory. Set `spa: true` to serve `index.html` for
extensionless browser navigation. Missing JS, CSS and image files still return 404.

## Next.js

Use `web: { framework: "next" }` with a Next project under `web`. Harness runs a
development server with Fast Refresh. In production it runs `next build` and serves the
compiled application with Next's request handler. Dynamic pages, API routes and streaming
responses run on the server. Use normal Next server output.

```toml
[web.apps.portal]
port = 3101
development = false
```

Each app can override the global switch. Production is the default. Remove the app's
section and reload to stop serving it. Ports must be unique. For JS addons, the same
declaration works inside `defineAddon({ web: ... })` or a default export.

## Other frameworks

Use a module relative to the web project to adapt another framework or a custom server.

```ts
@Addon({ web: { framework: "custom", entry: "server.mjs" } })
export default class Portal {}
```

```js
// web/server.mjs
import { buildApp, createDevHandler, createProductionHandler } from "./framework.mjs";

export async function dev({ server }) {
  server.on("request", await createDevHandler(server));
}

export async function build({ root }) {
  await buildApp(root);
}

export async function start({ server }) {
  server.on("request", await createProductionHandler());
}
```

The module receives `root`, `port` (the public loopback port), `development`, `addon`
and `output`. Harness supplies the Node HTTP server for `dev` and `start`. Register
request and optional upgrade handlers, then return. Harness binds the server.
For a custom static build, set `output: "dist"` and export `dev` and `build`.
For prebuilt HTML, use `web: { framework: "static", output: "public" }` in either mode.

## Java

Override `Addon.web()` and return a declaration. The web directory is relative to
`addons/<manifest-name>/`, alongside the JAR. The Java host also reads the `web` object
from `META-INF/harness-addon.json`.

```java
@Override
public WebApp web() {
  return WebApp.vite("web");
}
```

Use `WebApp.next("web")`, `WebApp.files("web", "public")` or
`WebApp.server("web", "server.mjs")` for other modes.

## Same-origin addon APIs

A JS or TS addon can declare the `web` capability and handle
`@EventHandler(Events.WebRequest)` with a `WebCtx`. Set `network = true` under
the app in `harness.toml` to enable the bridge. Harness forwards GET and JSON POST
requests under `/api/` exclusively to that addon. The handler receives the relative
path, method, body and its own cookie in `ctx.args`. It replies with
`ctx.ui.respond({ body, status })`. Use an empty token and zero expiry to clear a
cookie. The bridge checks the origin on POST and caps bodies at 4 KiB.

The addon authenticates its own sessions. It can request a second dispatch with
`ctx.ui.respond({ authenticate: { id, server } })`. Only take those fields from
a trusted server-side session. The second dispatch includes fresh game permissions,
`ctx.args.authenticated` and `ctx.args.metrics`. The identity can also include a
player ID as `history` to request transfer records. Use `inspect: { id, previous }`
to request player permissions, transfers and denials in `metrics.inspection`.
The optional `previous` server comes from a trusted profile for offline players.
Operators or users with
`harness.<addon>.view` or `harness.<addon>.manage` can read protected data.
Management operations additionally require OP or the manage permission and POST.
The operator can opt into aggregate server metrics for anonymous requests using
`preview = true`. The addon decides which public routes return those metrics.

The [dashboard addon](../extensions/dashboard/README.md) illustrates device approval,
session persistence, the SDK bridge and operator controls.

## Addon pages and operations

To contribute a table to a compatible web app, add a page to the addon metadata
and listen for its page ID. The host checks the optional permission for both
listing and reading. The app receives only columns and scalar cells.

```ts
import { Addon, EventHandler, Events, Listener } from "harness";
import type { EventCtx } from "harness";

@Addon({ pages: [{ id: "visits", title: "Visits", permission: "gallery.audit" }] })
export default class Gallery {}

@Listener
class Visits {
  @EventHandler(Events.WebPage, "visits")
  show(ctx: EventCtx) {
    ctx.ui.reply({ columns: ["Player", "Server"], rows: [[ctx.name, ctx.server]] });
  }
}
```

A protected web handler can use `ctx.ui.respond({ body: null, read: { type: "pages" } })`
to list pages. Use `{ type: "page", addon, id }` for a table, `{ type: "addons" }`
for the catalog, or `{ type: "regions", server }` for a Loom snapshot.
A table supports up to 16 columns and 256 rows. See the Social addon for a
Java provider and the quests addon for a TypeScript provider.

Use `dependencies: { required: ["inventory"], optional: ["economy"] }` to
resolve addons by manifest name. Harness orders an installed dependency before
its consumer. Missing required addons and dependency cycles fail startup or
reload. Missing optional addons are skipped. Existing `requires` declarations
continue to resolve services by name and exact version. Raw addon manifests use
`addon_dependencies` for named dependencies.

A web addon with the `services` capability receives resolved service versions
in authenticated `ctx.args.metrics.services`. It can issue a GET read with
`{ type: "service", service, version, method, data }`. The named service and
version must resolve through an addon or service dependency, or the provider
must list the web addon in `serviceConsumers` for that service. The provider receives
a normal service call with the caller name and verified game permissions. The
response is capped at 64 KiB. The [dashboard addon](../extensions/dashboard/README.md#react-pages-from-addon-services)
uses this bridge to render its React views.

The `WebOperation` types cover drain, reopen, evacuation, reload and settings.
A settings request includes the catalog revision, changed fields and an
`apply` flag. The host rejects stale revisions and validates the addon schema.
The requesting addon receives `WebResult` for attempted changes with the actor,
action, target and outcome. Scheduled jobs of network-enabled web addons
receive server, player and addon samples, including the runtime timeout count.

## Lifecycle

The operator enables each app by name. Web projects run as trusted code under the proxy
account. The framework process receives a limited environment, including `NODE_ENV`,
`HARNESS_WEB_ADDON` and `HARNESS_WEB_PORT`. Use project-local framework configuration
for application settings. The game addon and web process have separate JavaScript contexts.

Reload prepares the next set of sites before switching listeners. Rust keeps the previous
static files in memory until replacement succeeds. Each static output can contain up to
16,384 files and 256 MiB, including `index.html`. Use a dedicated output directory.
Framework builds write to their project directories. Allow up to five minutes for each
production build and 90 seconds for each server to start. The console reports each URL.

## Integration test

From the repository root, build Harness and install test dependencies into the ignored
build directory. The test starts an isolated proxy and creates temporary projects.

```powershell
cargo build
npm install --prefix build/web-tests vite@8.4.6 next@16.5.3 react@19.3.1 react-dom@19.3.1 ws@8.23.4
node tools/integration/web.cjs
```
