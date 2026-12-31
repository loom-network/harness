import { Field, Id, Model } from "harness";
import type { EventCtx, WebCtx, WebRequest } from "harness";
import { empty, merge, recordServer, update, type Baseline, type Minute } from "./aggregate";

@Model("stat_buckets")
class StatBucket {
  @Id id!: string;
  @Field({ type: "integer" }) time!: number;
  @Field({ type: "object" }) totals!: Minute;
}

@Model("stat_cursors")
class StatCursor {
  @Id id!: string;
  @Field({ type: "object" }) baseline!: Baseline;
}

type Measures = NonNullable<WebRequest["metrics"]>;
export type Range = "1h" | "24h";
const minute = 60_000;
const hour = 60 * minute;
const ttl = 7 * 86_400;

function scopeOf(metrics?: Measures) {
  return (metrics?.statisticsScope ?? "local").replace(/[^a-zA-Z0-9_.-]/g, "_");
}

function bucketId(scope: string, step: number, time: number) {
  return `${scope}.${step}.${time}`;
}

export async function sampleStatistics(ctx: EventCtx<Measures>, now: number) {
  const counters = ctx.args.operations;
  if (!counters) return;
  const scope = scopeOf(ctx.args);
  const cursors = ctx.db(StatCursor);
  const buckets = ctx.db(StatBucket);
  const cursor = await cursors.findById(scope);
  const baseline = { counters, addons: ctx.args.addons.map(({ name, timeouts }) => ({ name, timeouts })) };
  const sample = empty(counters.boundsMs);
  update(sample, baseline, cursor?.baseline);
  sample.peak = ctx.args.players.length;
  for (const server of ctx.args.servers.filter((server) => server.ready)) {
    recordServer(sample, {
      id: server.id, peak: server.players, tpsTotal: server.tps, msptTotal: server.mspt,
      p95: server.p95, count: 1,
    });
  }
  for (const step of [minute, hour]) {
    const time = Math.floor(now / step) * step;
    const id = bucketId(scope, step, time);
    const existing = await buckets.findById(id);
    const totals = existing?.totals ?? empty(counters.boundsMs);
    merge(totals, sample);
    buckets.save(buckets.create({ id, time, totals }), { ttl });
  }
  cursors.save(cursors.create({ id: scope, baseline }), { ttl });
}

function serverSummary({ id, peak, tpsTotal, msptTotal, p95, count }: Minute["servers"][number]) {
  return { id, peak, tps: tpsTotal / count, mspt: msptTotal / count, p95 };
}

export async function statistics(ctx: WebCtx, range: Range) {
  const scope = scopeOf(ctx.args.metrics);
  const time = Date.now();
  const [step, count] = range === "1h" ? [minute, 60] : [hour, 24];
  const end = Math.floor(time / step) * step;
  const times = Array.from({ length: count }, (_, i) => end - (count - 1 - i) * step);
  const db = ctx.db(StatBucket);
  const points = [];
  let combined: Minute | undefined;
  // Bound the amount of data returned per ODM read.
  for (let offset = 0; offset < count; offset += 3) {
    const ids = times.slice(offset, offset + 3).map((time) => bucketId(scope, step, time));
    const rows = await db.findByIds(ids);
    for (const row of rows) {
      combined ??= empty(row.totals.boundsMs);
      merge(combined, row.totals);
      points.push({ time: row.time, players: row.totals.peak, servers: row.totals.servers.map(serverSummary) });
    }
  }
  ctx.ui.respond({ body: {
    time, range, step, peak: combined?.peak ?? null,
    boundsMs: combined?.boundsMs ?? [], totals: combined?.totals ?? null,
    failures: combined?.failures.sort((a, b) => b.count - a.count).slice(0, 128) ?? [],
    servers: combined?.servers.map(serverSummary) ?? [],
    points: points.sort((a, b) => a.time - b.time),
  } });
}
