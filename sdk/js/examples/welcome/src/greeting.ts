import type { EventCtx } from "harness";

export function greeting(ctx: EventCtx, style = "friendly") {
  return ctx.lang(style === "formal" ? "welcome.formal" : "welcome.friendly", { player: ctx.name });
}
