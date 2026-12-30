# Harness roadmap

Harness will be a Rust proxy for Minecraft Java Edition. A Fabric companion mod will let Loom report capacity, reserve destinations and coordinate player handoffs. The first release should let a player join a network, switch servers and keep playing on the source server if a destination refuses admission.

## Release sequence

| Release | Milestones | What operators can do |
| --- | --- | --- |
| Local prototype | M01–M03 | Connect through Rust, see Loom health and route a login to one of two servers. |
| Private alpha | M04–M07 | Authenticate real players, handle Fabric negotiation and switch servers safely. |
| Public beta | M08–M11 | Balance arrivals, choose spawn points, drain servers and recover connections. |
| 1.0 | M12–M14 | Operate a single proxy, diagnose transfers, migrate routes and compare performance with Velocity. |
| 1.1 | M15–M17 | Install the optional social addon for messaging, friends and party transfers. |
| 1.2 | M18–M19 | Share selected player data across compatible servers and recover interrupted transfers. |
| 1.3 | M20–M21 | Extend routing and commands with Java, JavaScript, TypeScript and WebAssembly through the same Rust API. |
| 2.0 | M22–M24 | Run multiple proxies with coordinated capacity, presence and moderation. |

The release order and acceptance checks are proposals. Each milestone names its prerequisites and ends with a check that can be demonstrated. A release requires its milestone checks and the earlier release checks to pass.

## Starting assumptions

- Target Minecraft Java 1.21.1, JDK 21, Fabric Loader 0.16.14 and Fabric API 0.116.7+1.21.1, matching [Loom's current build](../loom/gradle.properties). Start with one Rust proxy, two Loom servers and an unmodified Java client. Add modded clients in M05.
- Use isolated loopback fixtures for early offline sessions. Require online authentication and verified forwarding before admitting players to a shared network.
- Keep connection state, routing and admission decisions in Harness. Keep live game state and player activation on Loom's owning thread. Exchange immutable snapshots and explicit requests over a versioned companion protocol.
- Start with a single world clock per Loom server. Use region metrics to choose among destinations Loom advertises. Live region migration would require a separate world-state ownership and recovery design.
- Use the existing [Loom stress fixtures](../loom/tools/stress/README.md) for repeatable workloads. Extend them with proxy-specific scenarios and use real clients to verify login, mod negotiation and the visible result of a switch.

## Local prototype

### M01 · Rust proxy and ordered packet processing

**Build.** Create the Rust executable, configuration loader and asynchronous listener. Implement status ping, handshake, login, configuration and play for the target version. Relay a session to one configured Loom backend. Handle compression, disconnects and graceful shutdown. Process different connections concurrently while keeping packet order within each session.

**Verify.** A vanilla client sees the configured server list entry, joins, moves, chats and reconnects. Run the four-client fixture with one stalled reader. The other clients continue playing, queues stay bounded and shutdown releases every session.

### M02 · Loom companion and live health

**Requires M01.** Add a Fabric companion that registers a stable server ID, a fresh boot ID, protocol version and capabilities. Publish readiness, player count, capacity, TPS, tick duration, worker activity, queue depth and region overload where available. Read snapshots through Loom's existing metrics and schedule game actions on the owning thread. Authenticate the companion connection and expire stale reports.

**Verify.** Compare reports with Loom's engine commands during idle and overloaded runs in both ticking modes. Restart a backend under the same name. Harness discards the old boot's reports and waits for fresh readiness before routing there.

### M03 · Server registry and initial routing

**Requires M02.** Configure named servers, groups, hostname routes, game modes, a default lobby and ordered fallbacks. Validate references and reject fallback loops. Select a ready destination at login and expose the chosen route and reason to operators.

**Verify.** Two hostnames reach their intended servers. A stopped, full or stale backend leads to the configured fallback. With no eligible server, the client receives a clear disconnect reason and the attempt ends.

## Private alpha

### M04 · Online authentication and secure identity forwarding

**Requires M03.** Complete Java online-mode login and client encryption. Forward verified UUID, name and profile properties including skins over an authenticated backend link. Bind each admission to the player, destination and current session. Restrict direct backend access. Add login rate limits, packet and decompression limits, timeouts and per-connection memory budgets.

**Verify.** A test account sees the same identity and skin on both backends. Direct joins, expired admissions and duplicate admissions cannot create a second session. A burst of failed logins leaves established players connected.

### M05 · Fabric compatibility and resource packs

**Requires M04.** Record backend requirements and client capabilities. Relay supported configuration exchanges and custom payloads. Track channels and resource packs per backend. Define which combinations permit a switch, require a reconnect or must be rejected. Give players the missing mod or pack requirement when known.

**Verify.** Exercise vanilla, compatible modded and missing-mod clients. Test optional and required pack refusal, cached packs and different channel sets. Record the supported combinations in a compatibility matrix.

### M06 · Player commands and server switching

**Requires M05.** Add permission-aware server discovery, player-selected routes, /server and /hub. Prepare the target connection while the source remains available. Coordinate client configuration, world and entity state, channels and packs on the same client connection. Show progress and a specific failure message. Start with server-local player data.

**Verify.** Switch repeatedly between two compatible backends and return to the hub without another login. Check movement, chat, commands, tab list and world state after each switch. A denied command or rejected destination leaves the player on the source.

### M07 · Reserved handoffs and rollback

**Requires M06.** Give each transfer an ID, session generation and deadline. Reserve a destination slot, check compatibility and prepare admission before freezing source gameplay. Commit ownership once, activate the destination and release the source. Cancel expired reservations and resume the source on pre-commit failure. Resolve uncertain commits against the recorded decision before activating either side.

**Verify.** Interrupt each stage with a timeout, disconnect, duplicate callback or destination rejection. Confirm one active owner at most, no leaked slots and a single terminal outcome. Test failures after client reconfiguration begins and document when the client must reconnect.

## Public beta

### M08 · Load-aware matchmaking

**Requires M07.** Filter by permissions, compatibility, readiness and available slots including reservations. Rank eligible servers using sustained tick latency, queue pressure and spare capacity. Add smoothing and a cooldown for automatic placement. Respect explicit server choices within admission limits.

**Verify.** Run a player surge against equally populated servers while one runs a heavy farm. New arrivals favor the healthier server. A brief spike does not trigger repeated moves. Record why each candidate was selected or skipped.

### M09 · Region-aware placement

**Requires M08.** Let Loom advertise named spawn points with dimension, capacity, readiness and current region health. Revalidate the chosen destination on the server thread before admission. Handle region splits, merges and unloaded chunks by refreshing the mapping from named destinations to regions.

**Verify.** Fill one spawn point and overload another. New players reach a healthy eligible location. If a region changes during reservation, Loom revalidates placement or releases the slot and Harness retries within the deadline.

### M10 · Maintenance and rolling restarts

**Requires M09.** Add operator controls to drain, reopen and inspect a server. Stop new admissions during draining, finish or cancel pending transfers and move eligible players in batches to a maintenance lobby. Report remaining players and blocked moves before declaring the server ready to stop.

**Verify.** Restart both backends in sequence with active players. New arrivals avoid the draining server. A full lobby pauses evacuation and reports the shortage. A restarted server accepts traffic only after a fresh readiness report.

### M11 · Backend failure and session recovery

**Requires M10.** Detect lost connections and expired heartbeats. Route affected players to a compatible fallback with bounded retries. Restore confirmed proxy session details such as route, permissions and party membership when available. Reconcile interrupted handoffs before admitting the player elsewhere. Preserve backend-local saves for the next visit.

**Verify.** Stop a backend during play and at each switch stage. Players reach a healthy fallback or receive a clear reconnect message. A restarted backend cannot reclaim an active session. Test the case where every fallback is unavailable.

## 1.0 · Single-proxy operations

### M12 · Configuration, telemetry and transfer history

**Requires M11.** Validate and apply configuration changes as one revision. Keep the prior revision on failure and pin in-flight transfers to their starting revision. Expose Prometheus metrics for login latency, admission, queue depth, backend health and transfer outcomes. Store bounded per-player histories with stage timings and failure reasons.

**Verify.** Reload routes while players switch. An invalid reload leaves working routes active. Trace a slow switch from the player's history to the delayed stage and compare aggregate counts with the test run.

### M13 · Velocity migration

**Requires M12.** Provide an optional Velocity importer with a preview of server lists, forced hosts, fallback order and forwarding settings. Report unsupported settings and require explicit activation of the generated configuration. Dashboard work and viewer roles are deferred.

**Verify.** Use the CLI to inspect health and drain a backend. Import a representative Velocity configuration, compare route choices and confirm the preview omits secret values.

### M14 · Performance and release qualification

**Requires M13.** Compare Harness and Velocity on the same hardware, Minecraft version, Loom build, backend settings and client workload. Pin both proxy versions. Run warm-up and repeated trials with four, twelve and thirty-two clients, then increase load until a defined service limit is reached. Include login bursts, repeated switches, slow readers, overloaded regions and rolling restarts.

**Verify.** Publish median, p95 and p99 login and switch latency, failed transfers, backend tick duration, proxy CPU and memory, and sustained player capacity. Compare fixed routes separately from load-aware routing. Set numerical release budgets from the first baseline before tuning. Require the agreed budgets, the compatibility matrix and all handoff checks to pass. Claim an improvement only for measured workloads.

## 1.1 · Social features and group transfers

### M15 · Network directory and private messages

**Requires M14.** Index active players by UUID and current name. Track server changes, disconnects and visibility permissions. Add network-wide private messages, reply, blocking and delivery feedback.

**Verify.** A message sent during a switch reaches the intended player once or reports failure. Hidden players stay out of public listings. Reconnecting with a changed name preserves identity and clears stale presence.

### M16 · Friends and parties

**Requires M15.** Persist friendships, invitations and privacy settings. Add party creation, invitation expiry, leader changes, leaving, removal and disbanding. Define what happens when a leader disconnects or a member reconnects.

**Verify.** Restart the proxy with pending invitations and active parties. Confirm membership and leadership recover consistently, expired invitations fail and blocked invitations stay blocked.

### M17 · Group matchmaking and transfers

**Requires M16.** Select a compatible destination for the entire party. Reserve all slots together and validate every member before commitment. Cancel the group on a pre-commit failure. After commitment, recover disconnected members against the same destination.

**Verify.** A four-player party bypasses a server with three free slots. A member declining a required pack releases all reservations. A disconnect after commitment preserves the destination for the returning member.

## 1.2 · Shared player state

### M18 · State policies and compatible snapshots

**Requires M17.** Define server groups with explicit policies for inventory, equipment, experience and position. Default to local saves. Specify snapshot versions, item components, mod registry compatibility and safe spawn rules. Capture and validate detached snapshots on the owning thread. Start with a disposable survival pair and keep minigame inventories separate.

**Verify.** Round-trip enchanted items, nested containers, equipment and experience through compatible fixtures. Reject incompatible registries and unsupported data before releasing the source. Check that an invalid saved position resolves to an approved spawn.

### M19 · Durable inventory transfers and crash recovery

**Requires M18 and Loom support for authoritative saves.** Coordinate source freeze, durable snapshot, destination staging, ownership commitment and save confirmation. Use transfer IDs and generations to make retries safe. Reconcile the journal with both world saves after interruption. Hold ambiguous admissions for recovery and expose the recorded decision to operators.

**Verify.** Crash each participant before and after every durable write, including during a group transfer. Restart in different orders and replay pending work. Check item counts and components, experience, position and single ownership against the last confirmed transfer. Enable shared inventories only for combinations that pass.

## 1.3 · Extensions

### M20 · Java SDK and Rust extension API

**Requires M14.** Define versioned Rust interfaces for commands, permissions, route selection and login, switch and disconnect events. Load Java addons from JARs. Specify event order, cancellation, time budgets and the data available at each stage.

**Verify.** A sample extension adds a command and selects a lobby. A slow or failing handler produces a recorded outcome within its deadline. Routes still enforce admission and ownership rules.

### M21 · Sandboxed WebAssembly plugins

**Requires M20.** Expose the supported extension events to WebAssembly with declared capabilities, bounded memory and execution time. Add plugin loading, version checks, reload and failure reporting.

**Verify.** Run a routing plugin alongside a command plugin. Exercise incompatible versions, unexpected termination and exhausted budgets. Other plugins and active sessions continue working through a reload.

## 2.0 · Multiple proxies

### M22 · Shared presence and session ownership

**Requires M15 and M19.** Coordinate sessions across proxies using expiring ownership records and generations. Share the directory, messages and party membership. Define reconnect behavior when a proxy disappears and when coordination is unavailable.

**Verify.** Connect the same account through two proxies concurrently. Confirm a single active session, consistent presence and correct message delivery. Stop the owning proxy and reconnect through the other with the last confirmed state.

### M23 · Coordinated capacity and group reservations

**Requires M22.** Make capacity checks and reservations authoritative across proxies. Coordinate party transfers spanning multiple proxies. Expire abandoned reservations and reconcile pending commitments after a restart or network interruption.

**Verify.** Race two proxies for the last slot and repeat with competing parties. Capacity stays within the limit. Recovery releases unused reservations and preserves committed ownership.

### M24 · Network-wide moderation and rolling proxy upgrades

**Requires M23.** Apply shared permissions, bans, mutes and kicks across proxies with operator identity, expiry and an audit trail. Drain one proxy at a time, route new connections to healthy instances and define the reconnect path for existing sessions.

**Verify.** Apply and expire a mute across both proxies, restart one and check enforcement and audit records. Upgrade the pair in sequence with active parties and ongoing transfers. Verify presence, capacity and player state after reconnection.

## Loom dependencies to track

| Area | Current starting point | Harness dependency |
| --- | --- | --- |
| Health | [LiveMetrics](../loom/engine-fabric/src/main/java/dev/loom/fabric/LiveMetrics.java) tracks worker activity, queue depth and batch timing. | M02 needs a stable snapshot interface. M09 needs named destinations and current region mappings. |
| Handoffs | [TransferCoordinator](../loom/engine-core/src/main/java/dev/loom/core/TransferCoordinator.java) models frozen ownership, reservations, generations and rollback. | M07 needs a player admission contract across servers. M17 needs group reservations. |
| Persistence | [Loom implementation status](../loom/docs/IMPLEMENTATION.md) lists standalone checkpoints and marker transfers alongside open player inventory and live world recovery work. | M19 requires authoritative player saves and recovery across both worlds. Track this against [Loom's roadmap](../loom/docs/ROADMAP.md). |

For the first prototype, demonstrate a vanilla client joining through Rust, a live Loom health report and a successful fallback when the preferred backend stops. That establishes the connection and routing path for authenticated testing.
