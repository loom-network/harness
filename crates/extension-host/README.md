# Extension contract

The Rust `harness-extension-api` crate defines version 1 inputs and outputs. Java and WebAssembly use the same JSON fields. The proxy sends detached snapshots. WebAssembly calls have a 200 ms dispatch deadline. Java calls have a one-second deadline, including up to 850 ms for the JVM response. A failed command handler returns zero to the proxy. A stopped JVM is restarted on the next event. The original command is never replayed. Run `reload` if the addon manifest changed.

Events include login, joined, resolve, command, switch, switched, tick, transfer_ready, transfer_cancelled, delivered and disconnect. Login precedes routing. The joined and switched events follow play entry. A tick normally runs every second. Resolve is read-only and can supply visible players and suggestions. Command and resolve requests go to the command owner.

Declare `events` for lifecycle callbacks, `routing` for destination requests, `cancel` for denials, `messages` for outbound messages, `groups` for transfer decisions and `storage` for persistent records. Requested routes still use normal eligibility and admission checks. See the [store guide](../../sdk/STORE.md) for model queries and provider configuration. Storage callbacks have a one-second host budget including database work. The runtime still applies its execution deadline. Individual events and replies are limited to 64 KiB.

## WebAssembly

Configure a module with a descriptor in the proxy config. Use a module path accessible to the proxy process.

```toml
[[extensions]]
name = "greetings"
version = 1
module = "addons/greetings.wasm"
commands = ["welcome"]
capabilities = ["events"]
```

Use a module with no imports. Export `memory`, `harness_version() -> i32` returning 1 and `harness_handle(ptr: i32, len: i32) -> i64`. The input is UTF-8 JSON at offset zero or at the offset from optional `harness_alloc(len: i32) -> i32`. Return a packed offset in the high 32 bits and length in the low 32 bits. A zero length means an empty output.

The host uses a fresh instance per call with 4 MiB linear memory and 12 million fuel units. A trap, version mismatch or exhausted limit fails the affected call or rejects a new revision. Use `cargo test -p harness-extension-host` for examples of budget and compatibility checks.
