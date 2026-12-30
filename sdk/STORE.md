# Harness addon storage

Declare the `storage` capability. Each addon gets a private namespace. The proxy handles connections and transactions for all runtimes. A callback can stage model writes alongside scoped key updates. The host checks the revision, constraints and indexes before committing. A conflict rejects the batch. Callbacks run once. SQLite uses an OS file lock per addon to coordinate proxies on the same host.

## Configuration

SQLite defaults to `addons/data/harness.sqlite` next to the proxy configuration. Set a custom path in `[store]` or select a remote provider.

```toml
[store]
provider = "postgresql"
url_env = "HARNESS_DATABASE_URL"
namespace = "harness"
pool_size = 8
```

Set the indicated environment variable before starting Harness. Use different variable names for source and destination when migrating. Each remote store needs its own database or namespace.

| Provider | Connection | Verification |
| --- | --- | --- |
| sqlite | Local file | Restart, import, migration, V8, Node, Java and two-proxy writes |
| postgres, postgresql | PostgreSQL URL | PostgreSQL 18, migration and model writes in V8, Node and Java |
| mongo, mongodb | MongoDB URI with database name or `database` in config | MongoDB 8.3, migration and model writes in V8, Node and Java |
| mysql, mariadb, tidb | MySQL URL | MySQL protocol, pending live tests |
| cockroachdb | PostgreSQL URL | PostgreSQL protocol, pending live tests |
| redis, valkey | Redis URL with hash and Lua support | Pending live tests |
| sqlserver, oracle, db2, odbc | ODBC connection string | Pending live tests |

ODBC requires the matching system driver and a driver manager. Use a case-sensitive database and transactional tables. Harness creates its tables on first connection. The generic ODBC provider uses `VARCHAR`, `BIGINT` and `TEXT`. The SQLite, PostgreSQL and MySQL families use pooled connections. ODBC serializes operations through a single connection.

MongoDB uses one atomic document per addon, subject to the BSON document limit. Redis uses a hash per addon. Configure persistence for Redis or Valkey. For large collections use a relational provider. Each record has a 64 KiB limit. Legacy keys and raw state share the event size budget. Model reads load separately in pages up to 256 rows and 64 KiB per response.

## Import and migration

On startup Harness imports `addons/data/<addon>.json` for each storage-enabled addon with an empty namespace. The original file remains available. Existing namespaces take precedence. Stop all proxy writers before copying a store. Use a separate destination configuration with the same addon names.

```text
harness.exe harness.toml store import
harness.exe harness.toml store status
harness.exe harness.toml store migrate destination.toml
harness.exe destination.toml store status
```

The migration copies missing records and verifies the result, including indexes and expiration times. A conflicting destination record stops the copy. Rerunning a partial migration resumes from matching records. After verification, use the destination store settings and restart the proxies. Keep the source available for recovery.

## Upgrading the bundled addons

The economy, ranks, quests, waypoints and Java social addons use typed collections. Stop the proxy and use Node 24 to convert a copy of the original SQLite database. Verify the converted copy before running the provider migration above.

```text
node tools/migration/odm.cjs original.sqlite converted.sqlite
node tools/migration/verify.cjs original.sqlite converted.sqlite
```

Use the converted file as the source for `store migrate`. The converter preserves expiry times, party links, balances, auction escrow and waypoint indexes. It rejects conflicting keys and unrecognized legacy fields. The local Windows deployment uses `tools/deploy/Migrate.ps1` to back up the configuration and database, convert and verify, copy to MongoDB, read the result back and update the installed addons.

## TypeScript and JavaScript

Use legacy TypeScript decorators or the same decorators in the Harness JS loader. Model IDs are strings up to 96 characters using letters, digits, periods, underscores and hyphens. Declare fields to persist. Methods and hydrated associations stay on the instance.

```ts
import { Model, Id, Field, Unique, Index, ref, type EventCtx } from "harness";

@Model("teams")
class Team {
  @Id id!: string;
  @Field({ required: true }) name!: string;
}

@Model("profiles")
class Profile {
  @Id id!: string;
  @Unique @Field({ required: true }) name!: string;
  @Index @Field({ type: "integer", min: 0 }) level = 0;
  @Field(ref(Team)) teamId!: string;
  team?: Team | null;
}

async function visit(ctx: EventCtx) {
  const profiles = ctx.db(Profile);
  const profile = await profiles.findById(ctx.player, { include: { team: true } });
  if (!profile) return;
  profile.level++;
  profiles.save(profile);
  ctx.ui.notice(profile.team?.name ?? "Unassigned");
}
```

Use `@Ref(() => Team)` for a forward declaration or `ref(Team, { as: "group" })` to choose the property name. Missing targets resolve to null. Populate nested relationships with `include: { team: { include: { owner: true } } }` up to four levels. Associations link by ID and have independent lifetimes.

`create` constructs a model. `insert` requires a new ID and `save` replaces or creates a record. `update` patches an existing record. `delete` removes by ID. Pass `{ ttl: seconds }` to insert or save for expiration. Use `find`, `findOne` or `count` with filters such as `{ level: { $gte: 5 } }`. Scalar equality uses declared indexes. ID reads see staged writes. Use `findByIds` to batch related lookups, including from argument suggestions. Filtered queries use the committed snapshot. Keep index declarations consistent across versions.

## Java

Use the annotations from `dev.harness.api.store` on fields or record components. The host binds the repository to the current callback.

```java
import dev.harness.api.store.*;

@Model("teams")
record Team(@Id String id, @Field String name) {}

@Model("profiles")
record Profile(
    @Id String id,
    @Field(unique = true) String name,
    @Ref(Team.class) String teamId,
    Team team) {}
```

```java
var profiles = reply.db(Profile.class);
var profile = profiles.findById(playerId, "team");
var members = profiles.find(Map.of("teamId", "blue"), 0, 25, "team");
profiles.save(new Profile(playerId, playerName, "blue", null));
```

Use `@Ref(value = Team.class, as = "group")` for a custom property. The related object is excluded from the saved record. Use `findOne`, `count`, `insert` and `delete` on the same repository.
