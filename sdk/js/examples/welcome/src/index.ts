import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, EventCtx } from "harness";
import { greeting } from "./greeting";

@Listener
class WelcomeListener {
  @EventHandler(Events.Joined)
  join(ctx: EventCtx) {
    ctx.ui.message(greeting(ctx));
  }
}

@Command("welcome", { description: "help.welcome" })
class WelcomeCommand {
  @Run
  run(ctx: CommandCtx) {
    ctx.ui.notice(greeting(ctx));
    return 1;
  }
}

@Command("welcomeas", { description: "help.style" })
class StyleCommand {
  @Arg("style", { type: "word", suggest: () => ["formal", "friendly"] })
  style!: string;

  @Run
  run(ctx: CommandCtx) {
    ctx.ui.notice(greeting(ctx, this.style));
    return 1;
  }
}

@Addon({ capabilities: ["events", "messages"] })
export default class Welcome {}
