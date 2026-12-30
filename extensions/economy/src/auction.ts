import { Arg, Command, Run } from "harness";
import type { CommandCtx, SuggestionCtx } from "harness";
import { ensureAccount, inventory, purchase } from "./wallet";
import { Lot, Inventory, Account } from "./models";

async function lotIds(_: string, ctx: SuggestionCtx) {
  return (await ctx.db(Lot).find({}, { limit: 256 })).map((lot) => lot.id);
}

async function find(ctx: CommandCtx, id: string) {
  const lot = await ctx.db(Lot).findById(id, { include: { seller: true, bidder: true } });
  if (!lot || !lot.seller || (lot.bidderId && !lot.bidder)) {
    ctx.notify("warning", "auction.unknown");
    return;
  }
  return lot;
}

function cosmeticName(ctx: CommandCtx, cosmetic: string) {
  return ctx.strings[`item.${cosmetic}`] ?? cosmetic;
}

@Command("auction", { description: "help.auction" })
class Listings {
  @Run
  async run(ctx: CommandCtx) {
    const lots = await ctx.db(Lot).find({}, { limit: 64 });
    if (!lots.length) ctx.notify("info", "auction.empty");
    for (const lot of lots) {
      ctx.sender.sendMessage(
        ctx.lang("auction.line", {
          lot: lot.id,
          name: cosmeticName(ctx, lot.cosmetic),
          price: lot.price,
          status: ctx.strings[ctx.now >= lot.close ? "auction.closed" : "auction.open"],
        }),
      );
    }
    return lots.length;
  }
}

@Command("auction sell", { description: "help.sell" })
class Sell {
  @Arg("cosmetic")
  cosmetic!: string;

  @Arg("price", { type: "int", min: 1, max: 100_000 })
  price!: number;

  @Run
  async run(ctx: CommandCtx) {
    const items = await inventory(ctx);
    if (!/^[a-z_]{1,32}$/.test(this.cosmetic) || !items.owned.includes(this.cosmetic)) {
      ctx.notify("warning", "auction.ownership");
      return 0;
    }
    const id = ctx.event_id.slice(0, 8);
    const market = ctx.db(Lot);
    if (await market.findById(id)) return 0;
    items.owned = items.owned.filter((item) => item !== this.cosmetic);
    if (items.equipped === this.cosmetic) delete items.equipped;
    ctx.db(Inventory).save(items);
    await ensureAccount(ctx, ctx.player);
    market.insert(
      market.create({
        id,
        sellerId: ctx.sender.id,
        cosmetic: this.cosmetic,
        price: this.price,
        close: ctx.now + 60,
      }),
    );
    ctx.notify("success", "auction.listed", { lot: id });
    return 1;
  }
}

@Command("auction bid", { description: "help.bid" })
class Bid {
  @Arg("lot", { suggest: lotIds })
  lot!: string;

  @Arg("price", { type: "int", min: 1, max: 1_000_000 })
  price!: number;

  @Run
  async run(ctx: CommandCtx) {
    const lot = await find(ctx, this.lot);
    if (!lot) return 0;
    const bidder = ctx.sender.id;
    if (
      ctx.now >= lot.close ||
      bidder === lot.sellerId ||
      bidder === lot.bidderId ||
      this.price <= lot.price
    ) {
      ctx.notify("warning", "auction.invalid");
      return 0;
    }
    if (!(await purchase(ctx, this.price))) return 0;
    if (lot.bidder) {
      lot.bidder.balance += lot.price;
      ctx.db(Account).save(lot.bidder);
    }
    ctx.db(Lot).save({ ...lot, price: this.price, bidderId: bidder });
    ctx.notify("success", "auction.accepted");
    return 1;
  }
}

@Command("auction collect", { description: "help.collect" })
class Collect {
  @Arg("lot", { suggest: lotIds })
  lot!: string;

  @Run
  async run(ctx: CommandCtx) {
    const lot = await find(ctx, this.lot);
    if (!lot) return 0;
    if (ctx.now < lot.close || ctx.sender.id !== (lot.bidderId ?? lot.sellerId)) {
      ctx.notify("warning", "auction.wait");
      return 0;
    }
    if (lot.bidderId && lot.seller) {
      lot.seller.balance += lot.price;
      ctx.db(Account).save(lot.seller);
    }
    ctx.db(Lot).delete(lot.id);
    const items = await inventory(ctx);
    if (!items.owned.includes(lot.cosmetic)) items.owned.push(lot.cosmetic);
    ctx.db(Inventory).save(items);
    ctx.notify("success", "auction.collected", { item: cosmeticName(ctx, lot.cosmetic) });
    return 1;
  }
}
