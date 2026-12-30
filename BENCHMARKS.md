# Harness and Velocity measurements

Local Minecraft Java 1.21.1 fixtures on Windows 11, Core i5-14400F, 16 GB RAM, Java 21 and Node v24.16.0. Two fresh flat worlds used seed 424242, view and simulation distance 4, two Loom workers and 1 GiB JVM heaps. Hub used serial ticking and survival used parallel ticking.

Both proxies ran on loopback with offline identities. Harness used the Loom admission bridge. Velocity 3.5.1 build 615 used forwarding mode none, a 512 MiB heap and four active processors. The client and servers shared the host. These results describe short bursts on these builds.

After four warm-up clients each trial logged in batches of up to 24 at 10.1 second intervals. Clients switched to survival and back. One client paused reading for 400 ms on each switch.

Times are nearest-rank median / p95 / p99 in milliseconds from connection or command to the first position packet. Only successful samples contribute to latency. Failures count login timeouts / failed switches / unexpected disconnects. Tick figures are the p95 of sampled rolling world-loop p95 values for hub / survival. CPU is proxy usage as a percentage of one logical processor. RSS is peak sampled proxy working set in MiB.

| Proxy | Clients | Trials | Login ms | Switch ms | Failures | Tick ms | CPU % | RSS MiB |
| --- | ---: | ---: | --- | --- | --- | --- | ---: | ---: |
| Velocity | 4 | 2 | 1222 / 2275 / 2275 | 313 / 532 / 532 | 0 / 0 / 0 | 33 / 49 | 11.3 | 163 |
| Harness initial | 4 | 2 | 450 / 1391 / 1391 | 399 / 897 / 897 | 0 / 0 / 0 | 33 / 48 | 6.1 | 12 |
| Velocity | 12 | 2 | 2017 / 3366 / 4177 | 627 / 1200 / 1470 | 0 / 0 / 0 | 59 / 47 | 16.4 | 171 |
| Harness initial | 12 | 2 | 4594 / 7574 / 7867 | 1576 / 2848 / 3301 | 0 / 0 / 0 | 111 / 71 | 5.6 | 16 |
| Velocity | 32 | 2 | 1984 / 4374 / 5045 | 1394 / 2177 / 2391 | 0 / 0 / 0 | 88 / 95 | 13.3 | 182 |
| Harness initial | 32 | 2 | 2815 / 12164 / 13852 | 1237 / 9293 / 11400 | 0 / 32 / 32 | 178 / 50 | 10.3 | 20 |
| Harness tuned | 32 | 2 | 2114 / 5102 / 6031 | 1557 / 2781 / 3018 | 0 / 0 / 0 | 82 / 67 | 13.4 | 26 |
| Velocity | 40 | 1 | 4082 / 13262 / 14548 | 1893 / 3322 / 3673 | 1 / 2 / 0 | 96 / 65 | 13.3 | 200 |
| Harness initial | 40 | 1 | 2880 / 7610 / 8421 | 1903 / 3023 / 3279 | 0 / 0 / 0 | 113 / 65 | 15.3 | 22 |
| Harness tuned | 40 | 1 | 701 / 1369 / 1481 | 765 / 1220 / 1313 | 0 / 0 / 0 | 30 / 41 | 20.2 | 29 |

## Qualification

The configured limits are zero failures, login p95 at most 10 seconds, switch p95 at most 5 seconds and both servers at or below 50 ms. Both proxies exceeded the tick budget at 12 clients. The tuned Harness trials at 32 clients also exceeded it. The single 40-client result passed all limits for that run. Repeat testing is needed before setting capacity.

The initial Harness build lost 32 connections in its first 32-client trial. The tuned build allows 15 seconds of stale health for a live session and retains the three-second admission freshness check. Its two 32-client trials completed all 128 switches. The 40-client Velocity trial had one failed login and two missed switches from that client.

In a separate pressure scenario, survival ran at five ticks per second while four clients used the network route. The initial Harness build also completed rolling restarts of both backends with a client on the other server. The tuned restart attempt timed out. The matched Velocity run ended after the load trials. Sustained load and restart qualification remain open.

## Build identities

- Loom SHA-256 `40c1aa5bdb0caa21ea19f06bdb90933e07160e5ecda3aa47cce9d302b074201c`
- Velocity SHA-256 `b4e3164df5377346854dc6cb9e6a78022b1946ff69e89676313f5f6f1c6f0fb3`
- Initial Harness SHA-256 `080c3413eec950904a8d05b9178ef334851406a0de8860a9c51da3efc016e9c3`
- Tuned Harness SHA-256 `5cc38e6dabb09344f27e890307380e9066e765bd6a3bbd8b8477777deaf4bdef`

Generate the table with `node tools/benchmark/report.cjs initial.json tuned.json velocity.json`.
