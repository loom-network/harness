# Harness Java SDK

Use Java 21. Build the API, host and example from the Harness root.

```powershell
../loom/gradlew.bat -p sdk/java check build :host:exampleJar
Copy-Item sdk/java/host/build/libs/harness-host-1.0.0.jar target/release/harness-host.jar
```

The operator installs the host once. Put `example-addon.jar` from `host/build/libs` in `addons/` next to the proxy configuration. Start the proxy or use its authenticated reload command. The example responds to `/example 3` and `/ex`. A bad JAR rejects the new revision and the old revision stays active.

Harness starts a managed JVM per JAR using `java` on PATH. Set `HARNESS_JAVA` to select the Java 21 executable or `HARNESS_JAVA_HOST` for an alternate host path. Java addons run with the proxy account's privileges. Install trusted JARs.

Override `Addon.web()` to declare a web project. See the [web hosting guide](../WEB.md) for Java declarations and proxy configuration.

## Build an addon

Use `api/build/libs/harness-api-1.0.0.jar` as a compile-only dependency. The host supplies the API and Gson. Package your implementation and any private dependencies in the addon JAR.

1. Implement `dev.harness.api.Addon` with a public no-argument constructor.
2. Put the fully qualified provider name in `META-INF/services/dev.harness.api.Addon`.
3. Include `META-INF/harness-addon.json` with a unique lowercase name, version and requested capabilities. The following minimal manifest registers commands without storage.

```json
{"name":"numbers","version":1,"capabilities":[]}
```

Use the [store guide](../STORE.md#java) for annotated Java records, indexes, references and migrations. Check named grants and Minecraft operator status with `event.hasPermission(name)`.

Register the tree in Java. Harness validates arguments and permissions before running the selected handler. The return value is an integer. Use the feedback object for messages.

```java
@Override
public void register(Commands commands) {
  commands.literal("count")
      .requires("numbers.use")
      .integer("amount", 1, 5)
      .executes((event, feedback) -> {
        int amount = event.integer("amount");
        feedback.notice("Counted " + amount);
        return amount;
      });
  commands.literal("c").redirect("count");
}
```

[Example provider](host/src/example/java/dev/harness/test/ExampleAddon.java) includes literal branches, dynamic suggestions, a player-list fork and persistent state. Register a `player` argument and use `event.player("name")` for a resolved UUID. A `players` argument accepts comma-separated names, `@a` or `@s`. A fork passes each distinct target in that argument and counts completed handlers.

Supported arguments include `bool`, `integer`, `long`, `float`, `double`, `word`, `string`, `greedy`, `uuid`, `player`, `players`, `server`, `mode` and manifest-defined `choice`. The proxy merges the command tree with backend commands and answers suggestions using Minecraft's transaction ID and UTF-16 range. `suggests` supplies live values for a named argument. An addon can handle `RESOLVE` to provide a player directory filtered for the requesting user.

Use `handle` for lifecycle events. See the [extension contract](../../crates/extension-host/README.md) for capabilities and deadlines.
