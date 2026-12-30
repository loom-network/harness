import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, EventCtx, Player } from "harness";

import { Assignment, Rank, ranks } from "./assignment";

@Command("rank", { description: "help.rank" })
class CurrentRank {
  @Run
  async run(ctx: CommandCtx) {
    const assignment = await ctx.db(Assignment).findById(ctx.player, { include: { rank: true } });
    const rank = assignment?.rank?.id ?? "member";
    ctx.notify("info", "rank.current", { rank: ctx.strings[`rank.${rank}`] });
  }
}

@Command("rank set", {
  permission: "harness.rank.manage",
  description: "help.set",
})
class SetRank {
  @Arg("player", { type: "player" })
  player!: Player;

  @Arg("rank", {
    type: "choice",
    values: [...ranks.map((rank) => rank.id), "member"],
  })
  rank!: string;

  @Run
  async run(ctx: CommandCtx) {
    const db = ctx.db(Assignment);
    if (this.rank === "member") {
      db.delete(this.player.id);
    } else {
      const rank = ranks.find((entry) => entry.id === this.rank);
      if (!rank) return 0;
      ctx.db(Rank).save(rank);
      db.save(db.create({ id: this.player.id, rankId: rank.id }));
    }
    ctx.notify("success", "rank.changed", {
      rank: ctx.strings[`rank.${this.rank}`],
    });
  }
}

@Listener
class Nameplates {
  private readonly teams = new Map<string, Map<string, string>>();

  @EventHandler(Events.Joined)
  @EventHandler(Events.Switched)
  @EventHandler(Events.Tick)
  async update(ctx: EventCtx) {
    const previous = this.teams.get(ctx.session);
    const current = new Map<string, string>();
    const players = ctx.network!.players;
    const assignments = await ctx.db(Assignment).findByIds(
      players.map((player) => player.id),
      {
        include: { rank: true },
      },
    );
    const byPlayer = new Map(assignments.map((entry) => [entry.id, entry.rank]));
    const groups = new Map<string, string[]>();
    for (const player of players) {
      const rank = byPlayer.get(player.id)?.id;
      if (!rank) continue;
      const names = groups.get(rank) ?? [];
      names.push(player.name);
      groups.set(rank, names);
    }
    for (const [index, rank] of ranks.entries()) {
      const id = `rank_${index}`;
      const players = groups.get(rank.id) ?? [];
      const members = players.sort().join(",");
      current.set(id, members);
      if (ctx.event === Events.Tick && previous?.get(id) === members) continue;
      if (!players.length) {
        ctx.ui.effect({ type: "remove_team", id });
        continue;
      }
      const prefix = ctx.lang("rank.prefix", {
        rank: ctx.strings[`rank.${rank.id}`],
      });
      ctx.ui.effect({
        type: "team",
        team: { id, players, color: rank.color, prefix },
      });
    }
    this.teams.set(ctx.session, current);
  }

  @EventHandler(Events.Disconnect)
  disconnect(ctx: EventCtx) {
    this.teams.delete(ctx.session);
  }
}

@Addon({ capabilities: ["events", "storage", "ui", "network"] })
export default class Ranks {}
