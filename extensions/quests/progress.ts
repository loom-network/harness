import { Field, Id, Model } from "harness";
import type { EventCtx } from "harness";

@Model("progress")
export class Progress {
  @Id id!: string;
  @Field({ type: "array" }) visited: string[] = [];
  @Field({ type: "boolean" }) explorer = false;
}

export async function recordVisit(ctx: EventCtx) {
  const servers = ctx.network!.servers.map((server) => server.id);
  const db = ctx.db(Progress);
  const progress = (await db.findById(ctx.player)) ?? db.create({ id: ctx.player });
  const visited = new Set(progress.visited);
  const first = !visited.has(ctx.server);
  visited.add(ctx.server);
  const count = servers.filter((id) => visited.has(id)).length;
  const completed = count === servers.length && !progress.explorer;
  if (first || completed) {
    progress.visited = [...visited];
    progress.explorer ||= completed;
    db.save(progress);
  }
  if (completed) {
    ctx.sender.title(ctx.lang("quest.title"), ctx.lang("quest.done"));
    ctx.sender.playSound("entity.player.levelup");
  }
  return { servers, visited, count };
}
