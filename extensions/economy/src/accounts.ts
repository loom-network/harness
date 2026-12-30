import { Arg, Command, Run } from "harness";
import type { CommandCtx, Player } from "harness";

import { record } from "./transactions";
import { Reward, Account } from "./models";
import { balance, adjust, purchase } from "./wallet";

const day = 86400;

@Command("balance", { description: "help.balance" })
class Balance {
  @Run
  async run(ctx: CommandCtx) {
    ctx.notify("info", "balance.current", { amount: await balance(ctx) });
  }
}

@Command("pay", { description: "help.pay" })
class Pay {
  @Arg("target", { type: "player" })
  target!: Player;

  @Arg("amount", { type: "int", min: 1, max: 1_000_000 })
  amount!: number;

  @Run
  async run(ctx: CommandCtx) {
    const { id, name } = this.target;
    if (!name || id === ctx.sender.id) {
      ctx.notify("warning", "pay.select");
      return 0;
    }
    if (!(await purchase(ctx, this.amount))) return 0;
    await adjust(ctx, id, this.amount);
    record(ctx, "Payment", ctx.name, name, this.amount);
    ctx.notify("success", "pay.sent", { player: name, amount: this.amount });
    const text = ctx.lang("pay.received", { player: ctx.name, amount: this.amount });
    ctx.ui.broadcast({ players: [id] }, { type: "chat", text });
    return 1;
  }
}

@Command("reward", { description: "help.reward" })
class DailyReward {
  @Run
  async run(ctx: CommandCtx) {
    const rewards = ctx.db(Reward);
    const next = (await rewards.findById(ctx.player))?.next ?? 0;
    if (next > ctx.now) {
      ctx.notify("info", "reward.wait", { seconds: next - ctx.now });
      return 0;
    }
    const amount = Number(ctx.config?.daily);
    if (!Number.isSafeInteger(amount) || amount < 1 || amount > 1_000_000) return 0;
    await adjust(ctx, ctx.sender.id, amount);
    record(ctx, "Daily reward", "Network", ctx.name, amount);
    rewards.save(rewards.create({ accountId: ctx.player, next: ctx.now + day }), { ttl: day });
    ctx.notify("success", "reward.claim", { amount });
    return 1;
  }
}

@Command("richest", { description: "help.richest" })
class Richest {
  @Run
  async run(ctx: CommandCtx) {
    const players = ctx.network!.players;
    const accounts = await ctx.db(Account).findByIds(players.map((player) => player.id));
    const amounts = new Map(accounts.map((account) => [account.id, account.balance]));
    const leaders = players
      .map((player) => ({ name: player.name, amount: amounts.get(player.id) ?? 0 }))
      .sort((a, b) => b.amount - a.amount || a.name.localeCompare(b.name))
      .slice(0, 10);
    for (const [index, player] of leaders.entries()) {
      ctx.sender.sendMessage(
        ctx.lang("ranking.line", {
          rank: index + 1,
          player: player.name,
          amount: player.amount,
        }),
      );
    }
    return leaders.length;
  }
}
