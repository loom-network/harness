import { Command, EventHandler, Events, item, Listener, Run } from "harness";
import type { CommandCtx, EventCtx, MenuCtx } from "harness";
import { balance, ensureAccount, inventory, purchase } from "./wallet";
import { record } from "./transactions";
import { Inventory } from "./models";

const goods = [
  { id: "heart", price: 20, icon: "poppy" },
  { id: "flame", price: 40, icon: "blaze_powder" },
  { id: "happy_villager", price: 60, icon: "emerald" },
];

async function equip(ctx: MenuCtx, product: (typeof goods)[number]) {
  const items = await inventory(ctx);
  if (!items.owned.includes(product.id)) {
    if (!(await purchase(ctx, product.price))) return;
    items.owned.push(product.id);
    record(ctx, "Cosmetic purchase", ctx.name, "Shop", product.price);
  }
  items.equipped = product.id;
  ctx.db(Inventory).save(items);
  ctx.ui.close();
  ctx.notify("success", "shop.equipped", { item: ctx.strings[`item.${product.id}`] });
}

@Command("shop", { description: "help.shop" })
class Shop {
  @Run
  async run(ctx: CommandCtx) {
    const items = await inventory(ctx);
    const menu = ctx.gui({
      id: "cosmetics",
      rows: 3,
      title: ctx.lang("shop.title", { coins: items.account?.balance ?? (await balance(ctx)) }),
    });
    for (const [index, product] of goods.entries()) {
      const owned = items.owned.includes(product.id);
      const icon = item(product.icon)
        .name(ctx.lang(`item.${product.id}`))
        .glint(owned)
        .lore(owned ? ctx.lang("shop.equip") : ctx.lang("shop.buy", { price: product.price }))
        .build();
      menu.slot(10 + index * 2, icon, (click) => equip(click, product));
    }
    menu.open();
  }
}

@Command("cosmetics off", { description: "help.off" })
class DisableCosmetics {
  @Run
  async run(ctx: CommandCtx) {
    const items = await inventory(ctx);
    await ensureAccount(ctx, ctx.player);
    delete items.equipped;
    ctx.db(Inventory).save(items);
    ctx.notify("info", "shop.disabled");
  }
}

@Listener
class EquippedCosmetic {
  @EventHandler(Events.Joined)
  async show(ctx: EventCtx) {
    const id = (await inventory(ctx)).equipped;
    if (!goods.some((product) => product.id === id)) return;
    ctx.sender.actionBar(ctx.lang("shop.equipped", { item: ctx.strings[`item.${id}`] }));
  }
}
