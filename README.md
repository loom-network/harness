# Harness

Harness is a Rust proxy that connects [Loom](https://github.com/loom-network/loom), Paper and Fabric servers into one Minecraft Java network. Players use one address and switch servers with `/server`, `/hub` and `/mode`. The backends target 1.21.1, and [newer clients can connect through the experimental protocol bridge](crates/protocol/COMPATIBILITY.md). Each backend keeps its own world and player saves.

## Build

Use Rust stable with edition 2024, JDK 21, and the sibling Loom project. The integration is part of Loom's Fabric server jar. Its login and control hooks activate when the backend has a config/harness.properties file.

```powershell
cargo build --release
../loom/gradlew.bat -p ../loom check :engine-fabric:build
```

Install the resulting Loom 1.21.1 jar from ../loom/engine-fabric/build/libs alongside Fabric API 0.116.7+1.21.1 on each Fabric Loader 0.16.14 backend. Use a separate directory and world for each server.

## Connect two servers

1. Copy harness.example.toml to harness.toml. Replace each placeholder with a different random 32-byte secret encoded as hex. Keep the configuration private. Match the backend ID, game port, control port and secret across the two configurations.
2. Set the following in each backend's server.properties. Use port 25567 for survival. The private servers depend on Harness for authentication, so enable the companion on every backend before starting them.

```properties
server-ip=127.0.0.1
server-port=25566
online-mode=false
enforce-secure-profile=false
```

3. Create config/harness.properties in each backend. This example is for hub. Use id=survival and port=25577 for the second server.

```properties
id=hub
port=25576
secret=REPLACE_HUB_SECRET
```

4. Start the backends, then start Harness. Check the health response for each server. The default configuration uses encrypted online-mode login through the Minecraft session service. The example listens locally. Set listen to the appropriate network interface for remote players. Keep the game and control ports of the backends on loopback.

```powershell
./target/release/harness.exe harness.toml
./target/release/harness.exe harness.toml status hub
./target/release/harness.exe harness.toml status survival
```

Connect to the proxy on port 25565. For local testing only, offline_fixture = true permits offline identities on a loopback listener. Harness rejects that setting on a public listener.

### Paper and Fabric backends

The adapters target Minecraft Java 1.21.1. Build them with JDK 21 and `gradle -p adapters :paper:jar :fabric:remapJar`. The jars are under `adapters/paper/build/libs` and `adapters/fabric/build/libs`. Each reports its capabilities to Harness and supports authenticated profiles, reservations, draining and game permissions. Loom also reports region placement, shared player-state checkpoints and managed instance retirement when configured.

Set `adapter = "paper"` or `adapter = "fabric"` in the matching `[servers.<name>]` entry. Both backends listen on `127.0.0.1` with `online-mode=false` and `enforce-secure-profile=false`. Their `harness.properties` file uses the same `id`, control `port` and control `secret` shown above.

- **Paper.** Place the adapter in `plugins/` and put `harness.properties` in `plugins/HarnessBackend/`. Set `forwarding_secret` on the Harness server entry to a different random secret. Match it in `proxies.velocity.secret` in `config/paper-global.yml`, enable `proxies.velocity.enabled`, and set `proxies.velocity.online-mode` to match Harness. Set `settings.bungeecord=false` in `spigot.yml`. [Paper forwarding configuration](https://docs.papermc.io/velocity/player-information-forwarding/)
- **Fabric.** Install the adapter and Fabric API in `mods/` on a Fabric Loader 0.16.14 server. Put `harness.properties` in `config/`. Select the `fabric` adapter and use its control secret for the ticket exchange.

## Routing

- Hostnames select servers or groups. Unmapped hosts use `default_route` when configured and the lobby otherwise. A group ranks eligible servers by smoothed tick latency, TPS, queue pressure, worker utilization, overloaded regions and remaining capacity. Ordered fallback lists apply to initial admission and recovery. Cycles fail configuration validation.
- /server lists available servers. /server survival chooses a backend, /hub returns to the lobby and /mode survival follows a configured mode. Loom supplies [game permissions](sdk/NETWORK.md#game-permissions). Operators can use all proxy and addon commands.
- A server may require registered client channels. A client with a missing channel receives a reason. Mark a server reconnect_only when its mods require fresh login negotiation. Harness forwards configuration and play payloads, clears the previous server's resource packs on switching and forwards pack responses.
- Optional spawn placement uses the current Loom region for each configured overworld position. Set placement = true for that server and add entries such as spawn.east=4,-60,4,1 in its harness.properties. The values are block coordinates and capacity. Use a loaded, safe location. Loom checks the floor, headroom, border, region and capacity at admission. A spawn slot stays occupied until the player leaves that backend.

### On-demand Loom startup

Give each instance its own prepared Loom directory, world, ports and control credentials. Add `on_demand` to its server entry and leave the instance stopped. Harness starts one eligible instance when a player requests a cold route or the route runs out of ready capacity. A route can still use its configured fallbacks during startup. The instance becomes eligible as soon as Loom reports readiness through its authenticated control endpoint. An in-game switch keeps the player on their current server and completes automatically once the destination can accept them. A player who needs to log in directly to a cold route can reconnect once it starts.

```toml
[servers.survival.on_demand]
executable = "java"
arguments = ["-Xmx4G", "-jar", "loom-1.21.1.jar", "nogui"]
directory = "servers/survival"
startup_seconds = 90
idle_seconds = 300
```

Paths in the launcher settings are relative to `harness.toml`, and the arguments run in the instance directory. A bare executable name uses `PATH`. Launch definitions for running managed instances require a Harness restart to change. The launcher passes arguments directly and keeps Loom's output visible in the Harness terminal.

With a Loom build that supports instance retirement, Harness asks the server to save and shut down after the configured idle period. Loom checks its current boot, launch identity, players and reservations together before accepting. Set `idle_seconds = 0` to keep a managed instance running. A manually started backend stays under the operator’s control.

Harness records the launch in `.harness-instance.json` inside the instance directory. A replacement proxy can wait for that launch to finish, then manage the running instance. After adoption, the idle timer starts from the next confirmed empty health sample.

## Maintenance and recovery

```powershell
./target/release/harness.exe harness.toml drain survival
./target/release/harness.exe harness.toml status survival
./target/release/harness.exe harness.toml reopen survival
```

Draining from the console blocks new reservations. Harness runs up to four automatic transfers
to the maintenance server at a time. If the destination is full, players stay on the source and
Harness retries. A dashboard drain holds players until an operator queues a batch. New joins use
the eligible servers in their configured route. A queued move belongs to one player admission and specific source and destination server boots. Harness checks
Loom after each drain or reopen, including when the mutation response is lost. Wait for zero
players and reservations before stopping the backend. A backend restart creates a new boot ID
and clears the drain state. Harness waits for fresh health reports before admitting players.

To use an ordered route when hub drains, set `default_route` or map an entry hostname
to that route. Commands such as `/hub` still select their explicit destination.

```toml
default_route = "entry"

[ordered_routes]
entry = ["hub", "survival"]

[hosts]
"play.example.com" = "entry"
```

A switch reserves a slot, verifies the backend profile and confirms the reservation before releasing the source player. A rejected preparation leaves the source connection intact. Harness records the confirmed destination before client reconfiguration so reconnecting players can recover the last committed handoff. Backend connection loss triggers a bounded fallback attempt. Ctrl+C stops new connections and sends a shutdown message to active players.

### Two proxies on one address

Give each Harness proxy its own loopback game and admin ports and a unique `cluster.id`. Configure both with the same coordinator, gateway and reachable `cluster.replacement` address. The coordinator hosts the gateway and uses the shared admin token to check which proxies are accepting connections.

```toml
[cluster.gateway]
listen = "127.0.0.1:25565"
proxies = [
  {game = "127.0.0.1:25571", admin = "127.0.0.1:25581"},
  {game = "127.0.0.1:25572", admin = "127.0.0.1:25582"},
]
```

Run `harness.exe harness.toml coordinator`, then start the two proxies. Players connect to the gateway address. Use `proxy-drain` on one proxy before restarting it. New joins use the other proxy, and players on the draining proxy transfer through the gateway once the other proxy is ready. The coordinator restores their last confirmed Loom destination. Drain the second proxy after the first one is accepting connections again.

For automatic process failover on one host, run these as four supervised processes using the same cluster configuration:

```text
harness.exe harness.toml coordinator --control-only
harness.exe harness.toml coordinator --control-only --standby
harness.exe harness.toml gateway
harness.exe harness.toml gateway --standby
```

The coordinator standby waits for the ledger lock before taking over. The gateway standby takes over the public port. Players can reconnect on the same address and recover their session route after a gateway exit. The coordinator and gateway can be restarted independently. The lock and listener are local to the host. Short-lived addon broadcasts in the coordinator's memory expire on coordinator exit.

### Multiple proxy hosts

Use `cluster.postgres_namespace` in place of `cluster.state` to run coordinators on separate hosts against a shared PostgreSQL ledger. Give each proxy a unique `cluster.id`, use the same namespace across hosts, and set `HARNESS_COORDINATOR_DATABASE_URL` for each coordinator. Remote PostgreSQL connections require `sslmode=verify-full`. On each host, launch `harness.exe harness.toml coordinator --control-only` and `harness.exe harness.toml gateway` as separate processes. Each gateway can serve one or two local proxies. The PostgreSQL role needs access to the `harness_coordination_v1` table and permission to create it.

Point the public address and `cluster.replacement` at a source-preserving TCP load balancer in front of those gateways. Check health with a Minecraft status request so the balancer can exclude an ingress that has lost access to the ledger. Keep PostgreSQL and Loom reachable when a proxy host goes down. Use the same authenticated loopback game and control endpoints on both proxy hosts, for example through private tunnels to each backend. For database-host failover, use a PostgreSQL service with synchronous replication and a single writable primary.

The PostgreSQL coordinators serialize lease changes, handoffs, and queue updates against the same ledger. A reconnect can wait for the failed proxy's lease to expire before the surviving proxy claims the player. A gateway with a single local proxy stops accepting new connections during a drain. Automatic drain transfers require a second accepting local proxy.

Set `HARNESS_TEST_COORDINATOR_DATABASE_URL` to a disposable database and run `node tools/integration/postgres-failover.cjs` to simulate two sites. The test uses distinct coordinator, proxy and gateway processes and a shared public listener.

The [runnable EU and US example](examples/regional-cluster/README.md) gives each site a preferred Minecraft address with cross-site fallback and a `/region` command to see which proxy accepted the connection.

Run `harness.exe doctor harness.toml` against a running network. It checks the configured Minecraft protocols at the public entry, authenticates to management and coordination endpoints, and checks backend game ports, adapter capabilities, and on-demand directories. On Paper, it verifies the Velocity forwarding secret and confirms that the backend refuses an unreserved admission.

In-game switches to managed routes share a queue across both proxies. The coordinator preserves a player's ticket and position when they reconnect through the gateway. Players keep their place for up to 60 seconds away, within the route's startup deadline. They stay on the source server until it is their turn and the destination can accept them. The gateway authenticates the original client address with the cluster token so Paper can receive it through modern forwarding. To enable address forwarding on an existing gateway, upgrade the coordinator before the game proxies.

## Addons

Put trusted Java 21 addon JARs in `addons/` beside `harness.toml`. Install the Java host once as `harness-host.jar` beside the executable. Start Harness or run `reload` to discover the JARs. Each addon registers its own commands. Harness stores addon data in [the configured database](sdk/STORE.md) and imports existing JSON on first use. A proxy with an empty addon directory runs without Java.

- [Java SDK and example](sdk/java/README.md)
- [JavaScript and TypeScript projects](sdk/js/README.md)
- [Optional social addon](extensions/social/README.md)
- [Optional shared player state for Loom](extensions/player-state/README.md)
- [Addon web hosting and SSR](sdk/WEB.md)
- [WebAssembly and extension protocol](crates/extension-host/README.md)

## Operations

Type `help` at the `harness>` prompt. Use `reload` to validate and apply config and addon changes, `addons` to check loaded names, `list` for connected players, `status` for backend health, `history NAME` for recent transfers and `stop` to shut down. These commands work directly in the terminal without an admin listener. The console also accepts `drain SERVER`, `reopen SERVER`, `proxy-drain`, `proxy-reopen` and `metrics`.

Set `admin_listen = "127.0.0.1:25590"` at the top of the config and supply a random 32–128 character `HARNESS_ADMIN_TOKEN` to the proxy and CLI. The loopback API accepts a bearer token. GET `/metrics` returns Prometheus text. GET `/history/<uuid>` returns the latest 32 login and transfer records with stage timings. POST `/reload` validates a complete new revision before publication. In-flight switches retain their starting revision. Drain an endpoint before changing its address or credentials.

Players receive a routing reference after a rejected login or switch. Run `trace <UUID>` in the proxy console, use `harness.exe harness.toml trace <UUID>`, or request `GET /traces/<uuid>` on that proxy's admin listener. The trace shows the requested routes, candidate exclusions, admission attempts and stage timings. Each proxy keeps its most recent 2,048 traces in memory.

```powershell
./target/release/harness.exe harness.toml metrics
./target/release/harness.exe harness.toml history PLAYER_UUID
./target/release/harness.exe harness.toml reload
./target/release/harness.exe harness.toml import-velocity velocity.toml
./target/release/harness.exe harness.toml import-velocity velocity.toml --activate imported.toml
```

The importer uses the Harness config as a template for Loom endpoints and secrets. Preview the server order, forced hosts, forwarding settings and unsupported keys before writing a new config. Start Harness with the generated file to use it.

## Multiple proxies

Run the coordinator once using `harness.exe first.toml coordinator`. Each proxy needs a unique ID, listener and admin port. The coordinator and proxies share `HARNESS_CLUSTER_TOKEN` for session ownership and `HARNESS_ADMIN_TOKEN` for operator actions. These services run on loopback. Start the coordinator before the proxies.

```toml
[cluster]
address = "127.0.0.1:25618"
id = "88ab14e1-2b36-488c-b3f3-2e370d7ab31d"
state = "cluster/ledger.json"
replacement = "127.0.0.1:25566"
```

Create the ledger directory first and use a replacement address reachable by clients. The coordinator persists leases, last confirmed server and up to 4096 audit entries. A lease expires after 15 seconds without renewal. Loom arbitrates capacity for all proxies using the same backend.

```powershell
./target/release/harness.exe first.toml presence
./target/release/harness.exe first.toml moderate operator mute PLAYER_UUID spam 300
./target/release/harness.exe first.toml proxy-drain
./target/release/harness.exe first.toml proxy-reopen
```

Moderation actions include `ban`, `unban`, `mute`, `unmute` and `kick`. A zero duration means indefinite for bans and mutes. Proxy drain blocks new logins and sends the Minecraft transfer packet to existing sessions when a replacement is configured. Check presence before stopping a drained instance.

## Verification

Run `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the Loom root check. Run `node tools/quality/check-lines.cjs` to enforce the 300-line limit for authored Harness files and the Loom integration. See the [integration notes](tools/README.md) and [benchmark results](BENCHMARKS.md).
