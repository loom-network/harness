import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, WebCtx } from "harness";
import { approve } from "./auth";
import { request } from "./routes";
import "./events";

@Addon({
  name: "dashboard",
  capabilities: ["web", "storage", "events", "timers", "services"],
  jobs: [{ id: "monitor", every_seconds: 5 }],
  web: { framework: "vite", root: "web", spa: true },
})
export default class Dashboard {}

@Command("dashboard approve", { description: "help.approve" })
class Approve {
  @Arg("code", { type: "word" })
  code!: string;

  @Run
  run(ctx: CommandCtx) {
    return approve(ctx, this.code);
  }
}

@Listener
class DashboardRoutes {
  @EventHandler(Events.WebRequest)
  handle(ctx: WebCtx) {
    return request(ctx);
  }
}
