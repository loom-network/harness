# Harness EU and US example

Run two independent Harness sites on one Windows machine. Each site has its
own coordinator, proxy and gateway. The coordinators use a disposable shared
PostgreSQL ledger. Both proxies can reach the same disposable Loom hub and
survival worlds. The example listens on loopback and uses offline test
profiles, so it leaves an existing Minecraft cluster available at its usual
address.

| Minecraft address | Preferred proxy | Fallback |
| --- | --- | --- |
| `127.0.0.1:25800` | EU | US |
| `127.0.0.1:25801` | US | EU |

For a persistent operator installation, use [`Install-Regional.ps1`](../../tools/deploy/Install-Regional.ps1)
with built Harness and Loom artifacts. It installs a self-contained cluster
directory with online login, persistent worlds and PostgreSQL state, and
`Start.cmd`, `Start.ps1` and `Stop.ps1`. The installed scripts run independently
of these example fixtures.

```mermaid
flowchart LR
    euEntry["25800 · EU preferred"] --> eu["EU gateway, proxy and coordinator"]
    euEntry -. fallback .-> us["US gateway, proxy and coordinator"]
    usEntry["25801 · US preferred"] --> us
    usEntry -. fallback .-> eu
    eu --> db[(PostgreSQL ledger)]
    us --> db
    eu --> worlds["Shared Loom hub and survival"]
    us --> worlds
```

## Run it

The example uses Node 22 or newer, a built Harness executable, local Windows
PostgreSQL tools and the sibling Loom fixture with an accepted EULA. Build the
Harness player-state addon and patched Loom runtime as described in the
[integration guide](../../tools/README.md#reconnect-safe-handoffs). Set
`LOOM_STRESS_JAVA` to Java 21 if needed. `HARNESS_TEST_EXE`,
`HARNESS_TEST_LOOM_RUNTIME` and `HARNESS_TEST_LOOM_JAR` let you use existing
builds. Ports 25800–25801, 25820–25827, 25831–25832, 25841–25842 and 55442
must be free. `-PostgresPort` and `-PostgresBin` select the local database port
and binary directory.

```powershell
./examples/regional-cluster/Start.ps1 -Verify
```

`-Verify` joins both regional addresses, checks the in-game region labels,
tests concurrent claims, then takes down the entire EU site. The runner
reconnects through the EU address, checks that US owns each session, verifies
the inventory and FIFO queue, and restores EU. Both entrances stay up for
manual testing. The console prints the run directory with generated config
files and logs.

## Try failover from Minecraft

1. Join `127.0.0.1:25800`, run `/region`, then run `/server survival`. Keep a
   stack in your inventory for a reconnect check.
2. Type `fail eu` in the demo console. Your connection drops as the EU proxy,
   gateway and coordinator stop.
3. Reconnect to the same address. Allow up to 15 seconds for the old session
   lease to expire. `/region` should show US and the same world. Check your
   stack in the inventory.
4. Type `restore eu`. New connections to `127.0.0.1:25800` prefer EU again.
   Sessions already on US can keep playing there.

Use `status` to see which site each address currently selects. `fail us` and
`restore us` exercise the other direction. Run `verify` to repeat the automated
check while the example is empty, or `stop` to shut down the demo and its
database. Survival has one seat so the automated check can verify FIFO queue
order. The two Loom worlds keep their normal gameplay controls.

## Run on separate hosts

Use the generated EU and US configurations as a starting point. Give each
site a unique proxy ID and retain the same PostgreSQL namespace. Set
`HARNESS_CLUSTER_TOKEN` and `HARNESS_ADMIN_TOKEN` consistently across the
cluster. Point both coordinators at a reachable PostgreSQL primary with
`HARNESS_COORDINATOR_DATABASE_URL` and `sslmode=verify-full`. Route both sites
to the same Loom worlds over private networking with authenticated control
connections. Use a source-preserving TCP load balancer with Minecraft status
health checks in place of the local test ingress. Set `cluster.replacement`
to the reachable player address and use online authentication on public
listeners. See [the production setup](../../README.md#multiple-proxy-hosts).
