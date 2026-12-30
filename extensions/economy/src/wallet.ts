import type { EventCtx } from "harness";
import { Account, Inventory } from "./models";

export async function inventory(ctx: EventCtx) {
  const db = ctx.db(Inventory);
  return (
    (await db.findById(ctx.player, { include: { account: true } })) ??
    db.create({ accountId: ctx.player })
  );
}

export async function ensureAccount(ctx: EventCtx, id: string) {
  const db = ctx.db(Account);
  if (!(await db.findById(id))) db.insert(db.create({ id }));
}

export async function balance(ctx: EventCtx, id = ctx.player) {
  return (await ctx.db(Account).findById(id))?.balance ?? 0;
}

export async function adjust(ctx: EventCtx, id: string, delta: number) {
  const db = ctx.db(Account);
  const account = (await db.findById(id)) ?? db.create({ id });
  account.balance += delta;
  db.save(account);
}

export async function purchase(ctx: EventCtx, amount: number) {
  const available = await balance(ctx);
  if (available < amount) {
    ctx.notify("warning", "balance.insufficient", { price: amount, balance: available });
    return false;
  }
  await adjust(ctx, ctx.player, -amount);
  return true;
}
