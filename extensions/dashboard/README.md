# Harness Dashboard

Install this project as `addons/dashboard`. The game entry is `src/index.ts`.
Run `bun install --frozen-lockfile` and `bun run check` in `web`. The proxy
hosts the Vite app and forwards same-origin API requests to the addon.

```toml
[web.apps.dashboard]
port = 3100
development = false
network = true
preview = true
```

Set `development = true` for HMR. In production, Harness builds the app and
serves the static output. Use `reload` to switch modes.

Open http://127.0.0.1:3100/ and run the displayed `/dashboard approve CODE`
in Minecraft. Approve only a code from your own browser. Codes expire after
five minutes. A code can be approved and redeemed once. The browser receives
an HttpOnly, SameSite Strict cookie. The addon stores a digest of the session
token in the configured Harness database for up to 12 hours. Signing out
removes the session. Pending approvals expire when the addon reloads.

Loom OPs can view and manage the network. The named permissions
`harness.dashboard.view` and `harness.dashboard.manage` grant read-only and
management access respectively. Named grants require a connected player.
Offline OP sessions are checked against the last server's operator list.
The proxy rechecks permissions on each protected request.

The public `/status` page shows server health and aggregate counts. It omits
player names, transfer history, addon statistics and management controls.
Set `preview = false` to disable public data. All listeners bind to loopback.
The addon samples every five seconds. The overview chart shows up to 15 minutes
of samples since the addon started. If Loom cannot verify permissions, protected
requests return 503 and keep the session. The dashboard retries when Loom
recovers. Removing a grant immediately blocks access on the next request.

## Operations

- Players lists online players and the 1,024 most recent profiles. The addon
  saves the last 32 transfers and 32 permission denials per player. Denials
  contain command literals and the missing permission, excluding arguments.
- Regions reads live Loom snapshots. Each server reports up to 128 regions
  and 4,096 chunks, prioritizing occupied areas. Worker time covers five seconds.
- Drain blocks admission. Use batches of 1–16 players to move existing
  sessions. On a single proxy, Harness can gracefully restart an on-demand
  Loom process it started after verifying its boot, drain, player count and
  reservations. The action completes when the new boot accepts players.
  Externally launched and adopted processes use their server console.
- Routing shows recent attempts and opens trace IDs from join feedback,
  player history and transfer incidents. It shows candidate decisions, admission
  attempts and stage timings from the proxy's bounded in-memory trace history.
- Statistics shows the last hour or day and keeps per-proxy minute and hour
  summaries for seven days in the configured store. It reports sampled player peaks, join and
  transfer attempts with approximate p50 and p95, completed local queue waits,
  backend tick performance, addon timeouts, and failures by backend and protocol.
- Addons shows registered commands, permissions, service dependencies and
  editable settings. Preview validates without writing. Apply reloads the
  network and restores the prior configuration if reload fails. Rollback
  restores one prior revision. Environment-backed fields stay private.
- Addons can contribute permission-checked tables. Social lists parties and
  Quests reports completion. Economy Transactions uses a React view with an
  action filter, searchable ledger and totals.
- Incidents records failed transfers and addon timeouts. Three
  consecutive samples below 18 TPS open an incident. It closes at 19 TPS.
- The audit log records management operations and session revocations.
  Incidents, audits and economy transactions expire after 30 days.

The [web SDK](../../sdk/WEB.md) documents the bridge. Run
`node tools/integration/dashboard.cjs` against the isolated Loom fixture to
exercise pairing, permissions, restart persistence and logout.

## React pages from addon services

Put `pages.json` and the JSX in the contributing addon's `dashboard/` directory.
Each page entry declares its title, permission, service, version, method and a
relative TSX entry. The addon can declare Dashboard as an optional dependency
and use `serviceConsumers` to expose the service to it. Dashboard discovers the
manifest and lists the tab when the service resolves and the viewer has the page
permission.

The TSX module default-exports a React component that receives a `data` prop.
Validate the service payload in the view. Vite compiles the view into Dashboard
and loads it when the tab opens. Reload Harness after adding a page or changing
its manifest.

Economy's [page manifest](../economy/dashboard/pages.json) and
[Transactions component](../economy/dashboard/transactions.tsx) are both in
Economy. The [ledger service](../economy/src/ledger.ts) verifies
`harness.economy.audit` before reading transactions.

## Minecraft server list

Managers can edit the multiplayer listing from **Servers**. The MOTD supports
two rows. Each MOTD or hover row accepts left, center and right columns. Use a
single column to anchor a line, or fill several to place them together. Both
areas accept MiniMessage. Hover strings use the closest Minecraft legacy color.
Alignment follows the default client font. The wide editor previews the draft
using the same renderer as the Minecraft status response. Click the player
count in the preview to see the hover rows.

Leave the displayed counts blank to use live values. `{online}` and `{max}`
show the advertised counts. `{total_players}`, `{capacity}` and `{ready_servers}`
show current proxy players, backend capacity and ready servers. `{route}` and
`{version}` show the matched route and the status protocol's Minecraft version.

Saving updates subsequent pings immediately and writes `server-list.toml` beside
`harness.toml`. The displayed counts apply to the listing. Admission and backend
capacity still follow the server configuration.
