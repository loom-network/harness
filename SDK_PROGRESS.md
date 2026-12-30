# Harness SDK implementation tracker

Scope comes from the requested feature inventory. Each row tracks a distinct implementation and its verification. A partial row lists the working subset. The unchecked portions remain open. All SDK languages share the Rust contract, and each network feature can be installed separately.

## Addon migration and showcase

The five persistent proxy addons use the ODM. Java social profiles populate parties. Economy accounts link rewards, inventories, mailboxes and auction participants. Rank assignments populate rank definitions. Quest progress and waypoint ownership are stored per player. The migration test verified a MongoDB round trip including indexes and expirations. The showcase test exercised menu navigation, guestbook input, maps, displays, HUD, services and persistent favorites across reconnects.

## UI and assets

| ID | Deliverable | Status and evidence |
| --- | --- | --- |
| UI01 | Chest grids, per-player views, actions, buttons, disabled states, fillers, borders and slot updates | Partial. Live chest, confirmation and controls verified. Slot delta test pending |
| UI02 | Pages, tabs, nested menus, breadcrumbs, search, sorting, filters and templates | Partial. Selector has pages, search, sort, available filter and confirmation |
| UI03 | Click types, drag, hotbar, cooldowns, back, close, cancellation and item safety | Partial. Disabled shift-click, stale click, back and close verified |
| UI04 | Forms, typed fields, validation, toggles, sliders, dropdowns, conditional fields and multi-step flows | Partial. Multi-step inventory choice and chat field renderer. Slider uses step-validated numeric input |
| UI05 | Chat, anvil, sign, book, clickable choices, timeouts and return to menu | Partial. Chat, chest and clickable choices, anvil, cancellation, timeout and return to menu. Loom supplies a temporary sign and book with private chat fallback |
| UI06 | 1.21.6+ native dialogs with a compatible 1.21.1 renderer | Partial. 771 dialog codec and response validation tested separately. Live proxy supports protocol 767 |
| UI07 | Item builders, components, lore, enchantments, damage, glint, flags, heads, models and metadata | Partial. Item declarations and wire encoding implemented. Selector exercises names, lore, glint and metadata |
| UI08 | Rich text, gradients, click, hover, translations, keybinds, placeholders and themes | Partial. Structured text, MiniMessage, per-player locale files, addon defaults, local overrides and literal placeholders |
| UI09 | Action bars, titles, boss bars, tab lists, sidebars, teams, nameplates and notifications | Partial. Action bars, title timing, subtitle, boss bar, tab header/footer, sidebar scores and team colors verified |
| UI10 | Audio, effects, sound loops and fades, particles, fireworks and visibility | Partial. Sound, status effect and particle packets verified |
| UI11 | Virtual entities, holograms, displays, NPCs, equipment, poses and interactions | Partial. Text, item and block displays, player NPC profiles, poses and equipment. Text click and cleanup verified |
| AS01 | Image sources, decoding, compositing, resizing, palette conversion, text, tiles and partial updates | Partial. Local files, approved image endpoints, skin face extraction, crop, composite, resize, font rasterization, Minecraft palette, tiling and patch encoder |
| AS02 | Maps, wall mosaics, galleries, animations, QR codes, avatars, thumbnails and icons | Partial. QR, map pixels, optional chest thumbnails and a four-tile gallery tested. Map IDs in 1000000000–2000000000 |
| AS03 | Namespaced assets, textures, models, glyphs, fonts, sounds, translations, pack ZIPs, versions and publishing | Partial. `harness <config> pack <output-directory>` builds an immutable local ZIP from installed addon assets |
| AS04 | Base packs, overlays, cosmetics, preloading, responses, rollback and selective removal | Partial. Backend pack forwarding, party preflight, per-addon packs, status callbacks and removal |

## Network and developer APIs

| ID | Deliverable | Status and evidence |
| --- | --- | --- |
| NW01 | Player lookup, profiles, settings, presence, visibility, permissions and destination | Partial. Online sessions, skin, client settings, locale, region and previous server. Offline lookup open |
| NW02 | Audience filters for player, server, group, permission, party, region and network | Partial. Local audience filters including party and admission region, visibility provider and queue receipts. Coordinator relay for active remote sessions verified |
| NW03 | Server directory, groups, modes, aliases, tags, versions, load, capacity and region pressure | Partial. Per-viewer network snapshot and server selection verified |
| NW04 | Transfers, reconnect, return, spawn, groups, reservations, cancellation, retries and failures | Partial. Existing Loom admission and transfer tests |
| NW05 | Priority queues, wait estimates, matchmaking, affinity, skill, instances and ready checks | Partial. Optional queue, permission priority, brackets, wait estimates, capacity scoring and ready checks |
| NW06 | UI, preferences, HUD, packs, state and session continuity | Partial. Form progress, map and pack restoration across transfers. Existing optional shared player state |
| NW07 | Permission groups, inheritance, context, temporary grants, overrides and change events | Game-sourced operator status and Fabric grants, command refresh and permission events |
| NW08 | Lifecycle, chat, command, kick, transfer stages, health, capacity, UI and pack events | Partial. Login, chat, command input, kick, transfer stages, capacity changes, permissions, pack, UI and disconnect callbacks |
| NW09 | Typed pub/sub, request/reply, receipts, broadcasts, channels and services | Partial. Local audience broadcasts, targeted topic delivery, queue receipts, service request and reply |
| NW10 | Loom server-thread and region work, snapshots, world queries, teleportation, inventory, entities and backend commands | Partial. Live server-thread snapshots, player inventory, nearby entities, block below and checked teleport. Region jobs and command bridge open |
| DEV01 | Commands, decorators, predicates, suggestions, tooltips, aliases, redirects, forks and results | Partial. Command tree, typed results, JS and TS decorators, aliases, tooltips, suggestions, localized usage and permission-filtered help tested |
| DEV02 | Lifecycle, dependency ordering, versions, integrations and automatic cleanup | Partial. Revision reload, isolated hosts, service dependency order and version checks |
| DEV03 | Typed configuration, defaults, validation, migrations, environment overrides and callbacks | Partial. Per-addon JSON, typed defaults, rename migrations and opt-in environment overrides |
| DEV04 | Scoped storage, transactions, TTLs, counters, leaderboards, caching and database providers | Scoped keys, optimistic transactions, TTL, counters, typed models, indexes, references and migration. SQLite, MongoDB and PostgreSQL verified with V8, Node and Java. See [store guide](sdk/STORE.md) for the provider matrix. |
| DEV05 | Timers, cron, player and server jobs, distributed scheduling, timeouts and cancellation | Partial. Per-player delayed and repeating jobs, cron and interval jobs, distributed claims, replacement and cancellation. Disconnect and reload clear pending tasks |
| DEV06 | Versioned services, injection, cross-language invocation and compatibility checks | Partial. Versioned providers, required versions, JSON calls and reply callbacks |
| DEV07 | HTTP, webhooks, WebSocket, Discord, PlaceholderAPI, permission and economy integrations | Partial. Operator-registered endpoints, GET, webhook POST, response callback and optional Node WebSocket provider |
| DEV08 | Mocks, simulations, packet fixtures, previews, failure injection and deterministic clocks | Partial. Existing two-server fixtures |
| DEV09 | Logs, timings, traces, errors, resource usage and inspector | Partial. Console inspect with handler counts, failures and latency, existing history and metrics |
| DEV10 | Templates, generated types, autocomplete, local development, packaging, dependencies and documentation | Partial. Java and JS examples, decorator-based TypeScript generator, strict checks and SDK guide |

## Optional addons

| ID | Deliverable | Status |
| --- | --- | --- |
| ADD01 | Network selector and transfer confirmation | Partial. Selector addon verified against two Loom backends. Pack-based icons and queue estimates open |
| ADD02 | Friends and parties | Social JAR with friends and parties menu, privacy provider and party targeting |
| ADD03 | Global chat, moderation, announcements and staff tools | Partial. Cluster moderation, optional announcements and global chat |
| ADD04 | Cosmetics, ranks, economy, shops, auctions, mail and rewards | Partial. Economy, rewards and cosmetic shop verified. Ranks, mail and auction escrow added. Final settlement verification pending |
| ADD05 | Quests, leaderboards, homes, warps and NPCs | Partial. Online balance leaderboard, homes and warps. Explorer quests, rank displays and player NPCs implemented |
| ADD06 | Matchmaking and queue systems | Partial. Optional matchmaking addon with queue, ready checks and transfers |

## Local installation

The release build is running at `C:/MC-Servers/proxy` with nine addons. The hub and prisons control endpoints both reported protocol 767, the world capability and 16 workers. Minecraft status ping succeeded on 25565. The previous binaries and pending social update are in `C:/MC-Servers/backup-9b5ca455-fc01-4414-b0e3-973687cfa1e0`. The optional shared-state provider is staged under `C:/MC-Servers/optional`. Both servers still use their existing world saves.

## Verification log

The existing Harness integration targets Minecraft Java 1.21.1. Work uses disposable servers and protocol clients. Record the precise checks for each new feature here.

- All eight TypeScript addons now use decorated commands and listeners. The integration clients exercised announcements, global chat, ranks, exploration, matchmaking, waypoints, the economy and the selector.
- The selector opened a confirmation, returned to the list and confirmed a transfer using slot updates. The client received no additional open or close packets during navigation. Stale revisions and disabled buttons were rejected.

- The /help client opened the game, proxy and addon categories, searched for an unavailable command and selected a usage. The chat packet contained a hover hint and a clickable command prefix.
- The JS and TS decorator tests exercised embedded V8, the Node loader, shared command paths, permissions, optional arguments, player lookup, asynchronous suggestions, persistent counters, GUI callbacks and listener state across a transfer. The existing builder, package and reload tests passed.

- The local proxy loaded all nine addons in staging. After deployment, hub and prisons reported ready with 16 workers each. The proxy returned Minecraft 1.21.1 on port 25565.
- The language client switched locales, exercised custom entries, both override directories, fallback, literal MiniMessage input, command usage and repeated feedback in the action bar.
- Social and matchmaking ran together. Party transfers reached the destination and declined packs cancelled the whole group. The console test restarted a Java host and verified immediate reconnect after a kick.
- The scheduled job delivered an action bar. The announcement command returned a rich suggestion tooltip. The Node WebSocket provider passed a loopback echo test.
- `node tools/integration/ui.cjs` passed the selector, forged item changes, invalid revisions, disabled button, confirmation, back, transfer, search and HUD packet checks. The first test missed a window update when the previous screen's resync arrived first. The test now filters by window ID.
- Java SDK build and formatting checks passed. The TypeScript selector passed `tsc --noEmit`.
- MiniMessage packet test passed for color, bold and literal placeholder insertion. The shared formatter includes gradients, rainbow colors, hover text, click actions, fonts and translations.
- Resource pack ZIP metadata, SHA-1, SHA-256, repeatability and version changes passed. Local publishing uses a content-addressed filename.
- Live client decoded a two-color 128×128 QR map and filled map item. Simulated a successful pack response and verified the targeted remove packet. The test does not download a pack.
- Anvil rename and clickable chat submitted the typed name and color. Anvil item updates use the current window revision.
- `node tools/integration/audience.cjs` passed a two-server announcement, group filter, permission denial and queue counts. It cancelled one timer and used another to invoke a second addon’s versioned service.
- The two-client test verified profile snapshots, previous server, live Minecraft operator grants and loss of privileges on transfer. The service used a migrated setting from its own config.
- A client decoded a sidebar and text display, interacted with the hitbox and received both entity removals. The test waits for a real spawn position to keep the display within click range.
- `node tools/integration/queue.cjs` passed queue positions, cancellation, ready checks, transfer and wait estimates.
- `node tools/integration/economy.cjs` verified daily limits, cross-server payments, insufficient funds, a cosmetic purchase and stored balances.
- Loom root checks and the 1.21.1 Fabric build passed. `node tools/integration/world.cjs` read a player snapshot, inventory, nearby entities and block, saved a home, switched and returned to the saved location.
- `node tools/integration/http.cjs` used a loopback fixture for GET and POST, and rejected a request to an endpoint assigned to another addon.
- The 771 dialog codec test passed for a toggle, cancellation token isolation and the 767 fallback decision. Native dialogs require a 771 connection.
- The UI client decoded a team, visual effect and restored menu. Two clients verified global chat, literal MiniMessage content and a private topic publication.
- The resumed form preserved the first answer across a transfer and submitted the second on the new backend.
- The social integration exercised /social, name visibility, deliveries and a group transfer. The economy test verified delivery, one-time mail reads, cosmetic escrow and a bid.
- The TypeScript projects passed strict compilation. See [network API](sdk/NETWORK.md) for the configuration, SDK and addon entry points.
- The cluster test delivered a chat effect across proxies and verified shared party handoff. The UI test decoded an NPC profile, equipment and cleanup.
- The rank and quest test exercised an authorized rank grant, team display, server exploration and the generated TypeScript project. The SQLite driver passed an in-memory set, read and delete.
- The survey test passed a toggle, conditional team selector, rejected an invalid slider increment, submitted typed fields and cancelled a second form by closing its screen.
