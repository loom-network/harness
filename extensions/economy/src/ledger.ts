import { EventHandler, Events, Listener } from "harness";
import type { ServiceCtx } from "harness";
import { Transaction } from "./transactions";

@Listener
class Ledger {
  @EventHandler(Events.Service, "transactions")
  async list(ctx: ServiceCtx) {
    if (ctx.args.call.service !== "economy.ledger" || !ctx.sender.hasPermission("harness.economy.audit")) {
      return;
    }
    const entries = await ctx.db(Transaction).find({}, { sort: "time", descending: true, limit: 100 });
    ctx.services.reply({ transactions: entries.map(({ id, time, action, sender, recipient, amount }) => ({
      id, time, action, sender, recipient, amount,
    })) });
  }
}
