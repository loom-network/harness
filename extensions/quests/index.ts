import { Addon, Command, EventHandler, Events, item, Listener, Run } from "harness";
import type { CommandCtx, EventCtx } from "harness";

import "./page";
import { Progress, recordVisit } from "./progress";

@Listener
class Explorer {
  @EventHandler(Events.Joined)
  @EventHandler(Events.Switched)
  async visit(ctx: EventCtx) {
    await recordVisit(ctx);
  }
}

@Command("quests", { description: "help.quests" })
class ProgressMenu {
  @Run
  async run(ctx: CommandCtx) {
    const { servers, visited, count } = await recordVisit(ctx);
    const menu = ctx.gui({
      id: "quests",
      title: ctx.lang("quest.progress", { count: `${count}/${servers.length}` }),
      rows: Math.min(6, Math.max(1, Math.ceil(servers.length / 9))),
    });
    for (const [slot, server] of servers.slice(0, 54).entries()) {
      const done = visited.has(server);
      const icon = item(done ? "lime_wool" : "gray_wool")
        .name(server)
        .lore(ctx.lang(done ? "quest.visited" : "quest.todo"))
        .build();
      menu.slot(slot, icon);
    }
    menu.open();
  }
}

@Command("explorers", { description: "help.explorers" })
class Leaderboard {
  @Run
  async run(ctx: CommandCtx) {
    const players = ctx.network!.players;
    const records = await ctx.db(Progress).findByIds(players.map((player) => player.id));
    const visits = new Map(records.map((record) => [record.id, record.visited.length]));
    const leaders = players
      .map((player) => ({
        name: player.name,
        count: visits.get(player.id) ?? 0,
      }))
      .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name))
      .slice(0, 10);
    for (const [index, player] of leaders.entries()) {
      ctx.sender.sendMessage(
        ctx.lang("quest.line", {
          rank: index + 1,
          player: player.name,
          count: player.count,
        }),
      );
    }
    return leaders.length;
  }
}

@Addon({
  capabilities: ["events", "ui", "storage", "network"],
  pages: [{ id: "completion", title: "Quest completion" }],
})
export default class Quests {}
