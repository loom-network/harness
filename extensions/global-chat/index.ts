import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, EventCtx, Player } from "harness";

const muted = new Set<string>();
const lastMessage = new Map<string, number>();

function broadcast(ctx: EventCtx, message: string) {
  if (muted.has(ctx.sender.id)) {
    ctx.notify("warning", "chat.muted");
    return 0;
  }
  if (!message.trim() || message.length > 256) {
    ctx.notify("warning", "chat.length");
    return 0;
  }
  if (
    lastMessage.get(ctx.session) === ctx.now &&
    !ctx.sender.hasPermission("harness.chat.bypass")
  ) {
    ctx.notify("warning", "chat.slow");
    return 0;
  }
  lastMessage.set(ctx.session, ctx.now);
  const text = ctx.lang("chat.public", { server: ctx.server, player: ctx.name, message });
  ctx.ui.broadcast({}, { type: "chat", text });
  return 1;
}

@Command("global", { description: "help.global" })
class GlobalMessage {
  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  run(ctx: CommandCtx) {
    return broadcast(ctx, this.message);
  }
}

@Command("staffchat", { permission: "harness.staff", description: "help.staff" })
class StaffMessage {
  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  run(ctx: CommandCtx) {
    const text = ctx.lang("chat.staff", { player: ctx.name, message: this.message });
    ctx.ui.broadcast({ permission: "harness.staff" }, { type: "chat", text });
  }
}

const moderation = "harness.chat.moderate";

@Command("networkmute", { permission: moderation, description: "help.mute" })
class Mute {
  @Arg("target", { type: "player" })
  target!: Player;

  @Run
  run(ctx: CommandCtx) {
    muted.add(this.target.id);
    ctx.notify("success", "chat.block", { player: this.target.name ?? this.target.id });
  }
}

@Command("networkunmute", { permission: moderation, description: "help.unmute" })
class Unmute {
  @Arg("target", { type: "player" })
  target!: Player;

  @Run
  run(ctx: CommandCtx) {
    muted.delete(this.target.id);
    ctx.notify("success", "chat.unblock", { player: this.target.name ?? this.target.id });
  }
}

@Listener
class ChatListener {
  @EventHandler(Events.Chat)
  chat(ctx: EventCtx) {
    if (!ctx.config?.globalByDefault) return;
    ctx.ui.deny("");
    broadcast(ctx, ctx.argument);
  }

  @EventHandler(Events.Disconnect)
  disconnect(ctx: EventCtx) {
    lastMessage.delete(ctx.session);
  }
}

@Addon({
  capabilities: ["events", "cancel", "network", "ui"],
  settings: { version: 1, defaults: { globalByDefault: false } },
})
export default class GlobalChat {}
