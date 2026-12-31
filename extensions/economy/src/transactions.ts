import { Field, Id, Model } from "harness";
import type { EventCtx } from "harness";

@Model("transactions")
export class Transaction {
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
