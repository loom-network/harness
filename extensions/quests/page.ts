import { EventHandler, Events, Listener } from "harness";
import type { EventCtx } from "harness";
import { Progress } from "./progress";

@Listener
class Completion {
  @EventHandler(Events.WebPage, "completion")
  async show(ctx: EventCtx) {
    const db = ctx.db(Progress);
    const total = await db.count();
    const completed = await db.count({ explorer: true });
    ctx.ui.reply({
      columns: ["Quest", "Completed", "Started", "Completion rate"],
      rows: [["Explore the network", completed, total, total ? Math.round(completed * 1000 / total) / 10 + "%" : "—"]],
    });
  }
}
