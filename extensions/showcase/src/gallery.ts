import { EventHandler, Events, Listener, type EventCtx, type Item } from "harness";
import { panel, type Action } from "./navigation";

const first = 1_381_640_000;
const thumbnailPack = "407a1613-3658-4f6d-95f1-a4352e29dda1";
const loaded = new Set<string>();
const waiting = new Set<string>();

function map(id: number, name: string, ctx: EventCtx): Item {
  return {
    material: "filled_map",
    map_id: id,
    model: 913400 + id - first,
    name: ctx.lang("button." + name),
  };
}

export function gallery(ctx: EventCtx, back: Action) {
  if (!loaded.has(ctx.session) && !waiting.has(ctx.session)) {
    waiting.add(ctx.session);
    ctx.ui.pack({
      id: thumbnailPack,
      url: "asset:gallery.zip",
      sha1: "",
      prompt: ctx.lang("gallery.prompt"),
    });
  }
  const image = { id: first, asset: "moonlake.png" };
  ctx.ui.map(image);
  ctx.ui.map({ id: first + 1, qr: "/showcase" });
  ctx.ui.map({ id: first + 2, asset: image.asset, crop: [550, 150, 500, 500] });
  panel(
    ctx,
    "maps",
    [
      ["lake", "filled_map", (click) => click.ui.map(image), map(first, "lake", ctx)],
      [
        "moon",
        "filled_map",
        (click) => click.ui.map({ id: first + 2, asset: image.asset, crop: [550, 150, 500, 500] }),
        map(first + 2, "moon", ctx),
      ],
      [
        "qr",
        "filled_map",
        (click) => click.ui.map({ id: first + 1, qr: "/showcase" }),
        map(first + 1, "qr", ctx),
      ],
      ["mosaic", "painting", (click) => mosaic(click, back)],
    ],
    back,
  );
}

function mosaic(ctx: EventCtx, back: Action) {
  ctx.ui.map({ id: first + 3, asset: "moonlake.png", grid: [2, 2] });
  const menu = ctx.gui({ id: "showcase", title: ctx.lang("menu.title"), rows: 5 });
  menu.fill({ material: "black_stained_glass_pane", hide_tooltip: true });
  for (const [i, slot] of [12, 13, 21, 22].entries())
    menu.slot(slot, map(first + 3 + i, "mosaic", ctx));
  menu.slot(36, { material: "arrow", name: ctx.lang("menu.back") }, (click) =>
    gallery(click, back),
  );
  menu.back((click) => gallery(click, back));
  menu.open();
}

@Listener
class Gallery {
  @EventHandler(Events.PackStatus)
  pack(ctx: EventCtx) {
    const [id, status] = ctx.argument.split(" ");
    if (id !== thumbnailPack || status === "accepted" || status === "downloaded") return;
    const active = waiting.delete(ctx.session);
    if (status === "loaded") {
      loaded.add(ctx.session);
    } else {
      loaded.delete(ctx.session);
      if (active) ctx.notify("info", "gallery.declined");
    }
  }

  @EventHandler(Events.MenuClose)
  closed(ctx: EventCtx) {
    waiting.delete(ctx.session);
  }

  @EventHandler(Events.Disconnect)
  @EventHandler(Events.Switched)
  reset(ctx: EventCtx) {
    loaded.delete(ctx.session);
    waiting.delete(ctx.session);
  }
}
