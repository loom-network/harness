import { EventHandler, Events, Field, Id, Listener, Model } from "harness";
import type { EventCtx } from "harness";

@Model("transactions")
class Transaction {
  @Id id!: string;
  @Field({ type: "integer" }) time!: number;
  @Field({ type: "string" }) sender!: string;
  @Field({ type: "string" }) recipient!: string;
  @Field({ type: "integer" }) amount!: number;
  @Field({ type: "string" }) action!: string;
}

export function record(ctx: EventCtx, action: string, sender: string, recipient: string, amount: number) {
  const db = ctx.db(Transaction);
  db.insert(db.create({ id: ctx.event_id, time: Date.now(), sender, recipient, amount, action }),
    { ttl: 30 * 86400 });
}

@Listener
class Ledger {
  @EventHandler(Events.WebPage, "transactions")
  async show(ctx: EventCtx) {
    const rows = await ctx.db(Transaction).find({}, { sort: "time", descending: true, limit: 100 });
    ctx.ui.reply({
      columns: ["Date (UTC)", "Action", "From", "To", "Coins"],
      rows: rows.map((entry) => [
        new Date(entry.time).toISOString().slice(0, 19).replace("T", " "),
        entry.action, entry.sender, entry.recipient, entry.amount,
      ]),
    });
  }
}
