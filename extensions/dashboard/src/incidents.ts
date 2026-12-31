import { randomUUID } from "node:crypto";
import { Field, Id, Model } from "harness";
import type { EventCtx, WebCtx, WebRequest, WebTransfer } from "harness";

type Kind = "transfer" | "tps" | "addon";
type Metrics = NonNullable<WebRequest["metrics"]>;

@Model("incidents")
class Incident {
  @Id id!: string;
  @Field({ type: "integer" }) time!: number;
  @Field({ type: "string" }) kind!: Kind;
  @Field({ type: "string" }) server!: string;
  @Field({ type: "string" }) player!: string;
  @Field({ type: "string" }) detail!: string;
  @Field({ type: "boolean" }) open!: boolean;
  @Field({ type: "integer" }) resolvedAt?: number;
  @Field({ type: "string" }) traceId?: string;
  @Field({ type: "array" }) events: { time: number; detail: string }[] = [];
}

const drops = new Map<string, number>();
const timeouts = new Map<string, number>();
const ttl = 30 * 86400;

function create(
  ctx: EventCtx<unknown>,
  kind: Kind,
  server: string,
  player: string,
  detail: string,
  time: number,
  traceId?: string,
) {
  const db = ctx.db(Incident);
  const entry = db.create({
    id: randomUUID(),
    kind,
    server,
    player,
    detail,
    time,
    traceId,
    open: kind === "tps",
    events: [{ time, detail }],
  });
  db.insert(entry, { ttl });
}

export function transferFailed(ctx: EventCtx<{ target: string; reason: string; transfer?: WebTransfer }>) {
  const detail = "Transfer to " + ctx.args.target + " failed. " + ctx.args.reason.slice(0, 160);
  create(ctx, "transfer", ctx.server, ctx.name, detail, Date.now(), ctx.args.transfer?.traceId);
}

export async function monitor(ctx: EventCtx<Metrics>, time: number) {
  const db = ctx.db(Incident);
  const active = await db.find({ open: true }, { limit: 128 });
  for (const server of ctx.args.servers) {
    if (!server.ready) continue;
    const existing = active.find(
      (incident) => incident.kind === "tps" && incident.server === server.id,
    );
    const count = server.tps < 18 ? (drops.get(server.id) ?? 0) + 1 : 0;
    drops.set(server.id, count);
    if (!existing && count >= 3) {
      const affected = ctx.args.players
        .filter((player) => player.server === server.id)
        .map((player) => player.name);
      create(
        ctx,
        "tps",
        server.id,
        affected.join(", "),
        "TPS below 18 for three samples. Latest " + server.tps.toFixed(1),
        time,
      );
    } else if (existing && server.tps >= 19) {
      existing.open = false;
      existing.resolvedAt = time;
      existing.events.push({ time, detail: "Recovered to " + server.tps.toFixed(1) + " TPS." });
      db.save(existing, { ttl });
    }
  }
  for (const addon of ctx.args.addons) {
    const count = addon.timeouts - (timeouts.get(addon.name) ?? 0);
    timeouts.set(addon.name, addon.timeouts);
    if (count <= 0) continue;
    const detail = addon.name + " reported " + count + (count === 1 ? " timeout." : " timeouts.");
    create(ctx, "addon", "", "", detail, time);
  }
}

export async function incidents(ctx: WebCtx) {
  const list = await ctx.db(Incident).find({}, { sort: "time", descending: true, limit: 100 });
  ctx.ui.respond({
    body: list.map(({ id, time, kind, server, player, detail, resolvedAt, events, traceId }) => ({
      id,
      time,
      kind,
      server,
      player,
      detail,
      resolvedAt: resolvedAt ?? null,
      events,
      traceId: traceId ?? null,
    })),
  });
}
