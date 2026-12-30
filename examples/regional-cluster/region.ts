import { Addon, Command, EventHandler, Events, Listener, Run, type EventCtx } from "harness";

function showRegion(ctx: EventCtx) {
  ctx.ui.message(ctx.lang("region.active", { server: ctx.server }));
}

@Command("region", { description: "region.help" })
class RegionCommand {
  @Run
  run(ctx: EventCtx) {
    showRegion(ctx);
  }
}

@Listener
class RegionWelcome {
  @EventHandler(Events.Joined)
  join(ctx: EventCtx) {
    showRegion(ctx);
  }
}

@Addon({ capabilities: ["events", "messages"] })
export default class RegionalDemo {}
