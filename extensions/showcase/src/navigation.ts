import { item, type EventCtx, type Item, type MenuCtx } from "harness";

export type Action = (ctx: MenuCtx) => void | Promise<void>;
export type Button = [string, string, Action, Partial<Item>?];

export function panel(ctx: EventCtx, page: string, buttons: Button[], back?: Action) {
  const menu = ctx.gui({ id: "showcase", title: ctx.lang("menu.title"), rows: 5 });
  menu.fill({ material: "gray_stained_glass_pane", name: " ", hide_tooltip: true });
  menu.border({ material: "black_stained_glass_pane", name: " ", hide_tooltip: true });
  menu.slot(
    4,
    item("nether_star")
      .name(ctx.lang("page." + page))
      .glint()
      .build(),
  );
  const positions = [10, 12, 14, 16, 19, 21, 23, 25, 28, 30, 32, 34];
  for (const [index, [key, material, run, properties]] of buttons.entries()) {
    const icon = item(material)
      .name(ctx.lang("button." + key))
      .lore(ctx.lang("hint." + key))
      .build();
    menu.slot(positions[index], { ...icon, ...properties }, run, 150);
  }
  if (back) {
    menu.slot(36, item("arrow").name(ctx.lang("menu.back")).build(), back);
    menu.back(back);
  }
  menu.slot(44, item("barrier").name(ctx.lang("menu.close")).build(), (click) => click.ui.close());
  menu.open();
}
