# MC-Regional

Double-click `Start.cmd`, or run `Start.ps1` in PowerShell. The installed
Harness and Loom binaries run from here. Java 21, PostgreSQL and Node are
the system runtimes listed in `cluster.json`.

| Minecraft address | Preferred site | Fallback |
| --- | --- | --- |
| `127.0.0.1:25800` | EU | US |
| `127.0.0.1:25801` | US | EU |

Use a signed-in Minecraft Java client. The proxies perform online login and
the Loom game and control ports stay on loopback. Join either address, then
run `/region` to see your proxy and `/server survival` to change worlds.

In the cluster console, `status` shows which proxy serves each address.
Type `fail eu` to simulate losing EU, reconnect at the same address to try
US, then type `restore eu` to bring the preferred site back. Allow up to 15
seconds for the disconnected session lease to expire. The sites share the
same PostgreSQL ledger and Loom worlds.

Use `loom hub list` or `proxy eu addons` to send an operator command to a
node. The console prints the path to that node's log. Type `stop` or run
`Stop.ps1` from another PowerShell to shut down Harness and save the worlds.

| Directory | Contents |
| --- | --- |
| `bin` | Installed Harness executable |
| `proxies/eu`, `proxies/us` | Site config, addons and logs |
| `loom/hub`, `loom/survival` | Loom runtime, server configuration, logs and worlds |
| `postgres` | Persistent coordinator database and logs |
| `state` | Player checkpoints, operator credentials and supervisor state |

The two sites run on this machine. To put them on separate hosts, use private
links to the Loom backends, a shared PostgreSQL primary with verified TLS,
and a source-preserving health-checked load balancer.
