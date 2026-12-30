import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { Audience, CommandCtx, EventCtx } from "harness";

const permission = "harness.announce";

function announce(ctx: CommandCtx, audience: Audience, message: string) {
  const text = message.trim();
  if (!text || text.length > 512) {
    ctx.notify("warning", "message.invalid");
    return 0;
  }
  ctx.ui.broadcast(
    audience,
    { type: "chat", text: ctx.lang("message.body", { message: text }) },
    ctx.event_id,
  );
  return 1;
}

@Command("announce all", { permission, description: "help.all" })
class AnnounceAll {
  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  run(ctx: CommandCtx) {
    return announce(ctx, {}, this.message);
  }
}

@Command("announce server", { permission, description: "help.server" })
class AnnounceServer {
  @Arg("destination", { type: "server" })
  destination!: string;

  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  run(ctx: CommandCtx) {
    return announce(ctx, { server: this.destination }, this.message);
  }
}

@Command("announce group", { permission, description: "help.group" })
class AnnounceGroup {
  @Arg("group", {
    suggest: (_, ctx) =>
      Object.entries(ctx.network!.groups).map(([value, servers]) => ({
        value,
        tooltip: ctx.lang("group.tooltip", { servers: servers.join(", ") }),
      })),
  })
  group!: string;

  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  run(ctx: CommandCtx) {
    if (!Object.hasOwn(ctx.network!.groups, this.group)) {
      ctx.notify("warning", "group.unknown");
      return 0;
    }
    return announce(ctx, { group: this.group }, this.message);
  }
}

@Listener
class Receipts {
  @EventHandler(Events.BroadcastReceipt)
  queued(ctx: EventCtx) {
    const [, count] = ctx.argument.split(" ");
    ctx.notify("success", "message.queued", { count });
  }
}

@Addon({ capabilities: ["network", "ui"] })
export default class Announcements {}
