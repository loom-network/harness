# Harness integration checks

Run from the Harness root with Node 22 or newer. The fixture uses the sibling Loom workspace, its local server bundle and accepted EULA, and the minecraft-protocol dependency from Loom's stress fixture. It creates fresh worlds under build and binds only to loopback. Use free ports 25600–25603 and 25611–25612. The two test servers use parallel ticking off for hub and on for survival.

Build the Rust debug binary and the Loom jar first. Set LOOM_STRESS_JAVA to the Java 21 executable if the default java is a different version. For resource pack tests set HARNESS_PACK_TEST to 1 before starting the fixture. The clients answer pack prompts without downloading content.

```powershell
cargo build
../loom/gradlew.bat -p ../loom :engine-fabric:build
$env:HARNESS_PACK_TEST = '1'
node tools/integration/fixture.cjs
```

In another terminal start the proxy with the generated local configuration.

```powershell
./target/debug/harness.exe build/fixture.toml
```

After both servers report readiness, run these checks sequentially in a third terminal.

```powershell
./target/debug/harness.exe build/fixture.toml status hub
./target/debug/harness.exe build/fixture.toml status survival
node tools/integration/client.cjs
node tools/integration/admissions.cjs
node tools/integration/compatibility.cjs
node tools/integration/packs.cjs
node tools/integration/network.cjs
```

The network check changes the tick rate, toggles the whitelist, drains and reopens servers, and intentionally stops the disposable survival process to check crash recovery. Wait for the restart before another run. Stop Harness using Ctrl+C and shut down the fixture with the following command.

```powershell
Set-Content build/fixture.command quit
```

## Dashboard maintenance

With the two fixture servers running, set `HARNESS_JAVA` to Java 21 and
`HARNESS_JAVA_HOST` to the SDK host jar. Install the dashboard's locked web
dependencies and build the Social addon. Run `node tools/integration/dashboard.cjs`
with ports 25655–25658 and 25668 free and Loom's patched runtime prepared.
The test starts its own proxy, dashboard and on-demand Loom server.
It verifies drain and reopen ordering, lost control responses, new joins
during a drain, evacuation, managed restart, routing traces and stored statistics.

## Compatibility coverage

| Scenario | Evidence |
| --- | --- |
| Java 1.21.1 protocol client | Status ping, login, movement, chat, commands and repeated configuration exchanges on one connection. Recipe packet 119 uses a raw buffer because the fixture's parser misreads item components. |
| Authentication | Rust tests use a local session endpoint with an encrypted client exchange. The admission test checks forwarding of UUID and signed-property fields, replay, expiry, name mismatch and invalid control authorization. |
| Fabric channels | The protocol client registers and unregisters a test channel. Missing requirements block entry and leave an existing source connection usable. |
| Resource packs | Simulated loaded and declined responses, required-pack refusal, repeated pack IDs and clearing the old server's pack stack. |
| Routing and failure handling | Concurrent clients, a paused reader, spawn contention, duplicate login, whitelist rejection, draining, backend crash, reconnection and reduced tick rate. |

## Addons and operations

Build the Java SDK and social JAR as described in their READMEs. Run these checks sequentially with the two-server fixture up and the standalone proxy stopped. Each script starts its own proxy. Set `HARNESS_PACK_TEST=1` in both terminals to exercise a party refusal. The cluster check also uses ports 25604, 25618, 25623 and 25624.

```powershell
node tools/integration/commands.cjs
node tools/integration/store.cjs
node tools/integration/migration.cjs
node tools/integration/showcase.cjs
node tools/integration/audience.cjs
node tools/integration/scripts.cjs
node tools/integration/ui.cjs
node tools/integration/console.cjs
node tools/integration/extensions.cjs
node tools/integration/operations.cjs
node tools/integration/cluster.cjs
```

The checks cover tree merging, partial root and argument suggestions, redirects, bounded arguments, permissions, signed-format packets with empty signatures, JAR reload, visibility, delivery receipts, group cancellation, transfer history, shared ownership, moderation, proxy drain and a last-slot race.

For shared player state, build the Fabric addon and start a fresh fixture with `HARNESS_STATE_TEST=1` and the pack fixture disabled. Run `node tools/integration/state.cjs`. This check kills the disposable survival server. Send `quit` to the fixture when done.

## Reconnect-safe handoffs

Build the current Harness executable, prepare Loom's patched runtime with
`:engine-patches:prepareLocalRuntime`, and build the shared player-state provider.
Run `node tools/integration/recovery.cjs` with ports 25630–25632, 25635,
25641–25642, and 25651–25652 free. The runner starts isolated servers and
shares player checkpoints inside its temporary fixture. It pauses specific
control responses and the client configuration acknowledgement to stop
processes at known points in a transfer. It checks the resolved server, the
player's items, equipment, item components and experience, active ownership,
and reservations. The login trace links back to the interrupted handoff.

Set `HARNESS_RECOVERY_CLUSTER=1` to run the replacement-proxy cases with
ports 25633–25634 and 25636 also free. The second proxy first rejects a duplicate
connection, then admits the returning player after the old lease expires.
The committed case also restarts the coordinator using its saved ledger.

## Benchmark

Use a free set of fixture ports with the standalone fixture stopped. Set `LOOM_STRESS_JAVA` to a Java 21 executable. Place the pinned Velocity jar in `build/velocity-3.5.1-615.jar`. The runner verifies its digest. The default Harness path is `target/release/harness.exe`. Override the binary and Loom jar with `HARNESS_BENCH_PROXY` and `HARNESS_BENCH_LOOM`.

```powershell
node tools/benchmark/run.cjs velocity
node tools/benchmark/run.cjs harness
```

Each run writes samples to its own `build/*-bench-*/results.json`. Use `BENCH_COUNTS` for a comma-separated client sequence, `BENCH_REPEATS` for repeated runs through 32 clients and `BENCH_SHORT=1` to skip pressure and restart tests. See the [matched measurements](../BENCHMARKS.md).

Real Microsoft account login, skin rendering, a graphical vanilla client, third-party mod combinations, sustained load and failure injection at every handoff stage remain open.
