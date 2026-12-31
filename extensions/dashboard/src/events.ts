import { randomUUID } from "node:crypto";
import { EventHandler, Events, Field, Id, Listener, Model } from "harness";
import type { CommandDenial, EventCtx, WebCtx, WebRequest, WebTransfer } from "harness";
import { monitor, transferFailed } from "./incidents";
import { sampleStatistics } from "./statistics/index";

@Model("profiles")
class Profile {
  @Id id!: string;
  @Field({ type: "string" }) name!: string;
  @Field({ type: "string" }) server!: string;
  @Field({ type: "integer" }) lastSeen!: number;
  @Field({ type: "array", max: 32 }) transfers: WebTransfer[] = [];
  @Field({ type: "array", max: 32 }) denials: CommandDenial[] = [];
}

@Model("audit")
class Audit {
  @Id id!: string;
  @Field({ type: "integer" }) time!: number;
  @Field({ type: "string" }) actor!: string;
  @Field({ type: "string" }) permission!: string;
  @Field({ type: "string" }) action!: string;
  @Field({ type: "string" }) target!: string;
  @Field({ type: "boolean" }) success!: boolean;
}

type Metrics = NonNullable<WebRequest["metrics"]>;
type Action = { action: string; target: string; success: boolean };
export const history: {
  time: number;
  server: string;
  players: number;
  tps: number;
  mspt: number;
}[] = [];

export function audit(ctx: EventCtx<unknown>, action: string, target: string, success: boolean) {
  const db = ctx.db(Audit);
  const permission = ctx.sender.hasPermission("*") ? "OP" : "harness.dashboard.manage";
  db.insert(
    db.create({
      id: randomUUID(),
      time: Date.now(),
      actor: ctx.name || ctx.player,
      permission,
      action,
      target,
      success,
    }),
    { ttl: 30 * 86400 },
  );
}

export async function records(ctx: WebCtx) {
  const entries = await ctx.db(Audit).find({}, { sort: "time", descending: true, limit: 150 });
  ctx.ui.respond({
    body: entries.map(({ time, actor, permission, action, target, success }) => ({
      time,
      actor,
      permission,
      action,
      target,
      success,
    })),
  });
}

export async function players(ctx: WebCtx) {
  const current = ctx.args.metrics!.players;
  const profiles = new Map(
    current.map((player) => [player.id, { ...player, online: true, lastSeen: Date.now() }]),
  );
  const db = ctx.db(Profile);
  for (let offset = 0; offset < 1024; offset += 128) {
    const stored = await db.find({}, { sort: "lastSeen", descending: true, limit: 128, offset });
    for (const { id, name, server, lastSeen } of stored) {
      if (!profiles.has(id))
        profiles.set(id, { id, name, server, lastSeen, online: false, queue: 0, region: -1 });
    }
    if (stored.length < 128) break;
  }
  ctx.ui.respond({ body: [...profiles.values()] });
}

function recent<T extends { time: number }>(live: T[], saved: T[]): T[] {
  const records = new Map<number, T>();
  for (const row of [...live, ...saved]) records.set(row.time, row);
  return [...records.values()].sort((a, b) => b.time - a.time).slice(0, 32);
}

export async function profile(ctx: WebCtx, id: string) {
  return ctx.db(Profile).findById(id);
}

export async function inspect(ctx: WebCtx, id: string) {
  const live = ctx.args.metrics!.inspection!;
  const saved = await profile(ctx, id);
  const transfers = recent(live.transfers, saved?.transfers ?? []);
  const denials = recent(live.denials, saved?.denials ?? []);
  ctx.ui.respond({ body: { ...live, transfers, denials } });
}

async function remember(ctx: EventCtx<unknown>, transfer?: WebTransfer, denial?: CommandDenial) {
  if (!ctx.server) return;
  const db = ctx.db(Profile);
  const saved = (await db.findById(ctx.player)) ?? db.create({ id: ctx.player });
  saved.name = ctx.name;
  saved.server = ctx.server;
  saved.lastSeen = Date.now();
  if (transfer) saved.transfers = recent([transfer], saved.transfers ?? []);
  if (denial) saved.denials = recent([denial], saved.denials ?? []);
  db.save(saved);
}

@Listener
class NetworkEvents {
  @EventHandler(Events.Joined)
  @EventHandler(Events.Switched)
  @EventHandler(Events.Disconnect)
  seen(ctx: EventCtx<{ transfer?: WebTransfer }>) {
    return remember(ctx, ctx.args?.transfer);
  }

  @EventHandler(Events.CommandDenied)
  denied(ctx: EventCtx<CommandDenial>) {
    return remember(ctx, undefined, ctx.args);
  }

  @EventHandler(Events.WebResult)
  operation(ctx: EventCtx<Action>) {
    audit(ctx, ctx.args.action, ctx.args.target, ctx.args.success);
  }

  @EventHandler(Events.TransferFailed)
  async failed(ctx: EventCtx<{ target: string; reason: string; transfer?: WebTransfer }>) {
    transferFailed(ctx);
    await remember(ctx, ctx.args.transfer);
  }

  @EventHandler(Events.ServerTimer, "monitor")
  async monitor(ctx: EventCtx<Metrics>) {
    if (!ctx.args.servers) return;
    const time = Date.now();
    for (const { id, tps, mspt, players } of ctx.args.servers) {
      history.push({ time, server: id, players, tps, mspt });
    }
    while (history.length && history[0].time < time - 900_000) history.shift();
    await monitor(ctx, time);
    await sampleStatistics(ctx, time);
  }
}
