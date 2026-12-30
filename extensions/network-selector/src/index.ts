import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, EventCtx } from "harness";
import { open, refresh, forget } from "./menu";

@Command("network", { description: "help.network" })
class Network {
  @Run
  run(ctx: CommandCtx) {
    open(ctx);
  }
}

@Command("network search", { description: "help.search" })
class Search {
  @Arg("query", { type: "greedy" })
  query!: string;

  @Run
  run(ctx: CommandCtx) {
    open(ctx, this.query);
  }
}

@Listener
class SelectorLifecycle {
  @EventHandler(Events.Tick)
  refresh(ctx: EventCtx) {
    refresh(ctx);
  }

  @EventHandler(Events.MenuClose)
  @EventHandler(Events.Switched)
  @EventHandler(Events.Disconnect)
  close(ctx: EventCtx) {
    forget(ctx.session);
  }
}

@Addon({ capabilities: ["ui", "network", "routing", "events"] })
export default class NetworkSelector {}
