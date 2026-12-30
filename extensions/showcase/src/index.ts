import { Addon, Arg, Command, Run, type CommandCtx, type EventCtx } from "harness";
import { panel, type Action } from "./navigation";
import { items, recordVisit } from "./collection";
import { forms } from "./forms";
import { openDialog } from "./dialogs";
import { gallery } from "./gallery";
import { clear, hud, scene } from "./scene";
import { network } from "./network";

function world(ctx: EventCtx, back: Action) {
  panel(
    ctx,
    "world",
    [
      ["snapshot", "clock", (click) => click.ui.world("snapshot", { type: "snapshot" })],
      ["inventory", "chest", (click) => click.ui.world("inventory", { type: "inventory" })],
      ["nearby", "spyglass", (click) => click.ui.world("nearby", { type: "nearby" })],
      ["block", "grass_block", (click) => click.ui.world("block", { type: "block" })],
    ],
    back,
  );
}

function text(ctx: EventCtx) {
  ctx.ui.close();
  const { adventure } = ctx;
  ctx.ui.chat(ctx.lang("text.greeting", { name: ctx.name }));
  ctx.ui.chat(
    adventure.click(
      adventure.hover(ctx.lang("text.link"), ctx.lang("text.hover")),
      "run_command",
      "/showcase",
    ),
  );
  ctx.ui.chat(adventure.join(ctx.lang("text.key"), adventure.keybind("key.jump")));
  ctx.ui.chat(adventure.translate("block.minecraft.lantern"));
}

const pages = {
  items: (ctx: EventCtx) => items(ctx, home),
  forms: (ctx: EventCtx) => forms(ctx, home),
  dialogs: openDialog,
  maps: (ctx: EventCtx) => gallery(ctx, home),
  network: (ctx: EventCtx) => network(ctx, home),
  world: (ctx: EventCtx) => world(ctx, home),
  scene,
  hud,
  text,
  clear,
};

function home(ctx: EventCtx) {
  panel(ctx, "home", [
    ["items", "diamond_sword", pages.items],
    ["forms", "writable_book", pages.forms],
    ["maps", "filled_map", pages.maps],
    ["scene", "armor_stand", scene],
    ["hud", "beacon", hud],
    ["text", "name_tag", text],
    ["network", "compass", pages.network],
    ["world", "grass_block", pages.world],
    ["clear", "milk_bucket", clear],
    ["dialogs", "lectern", pages.dialogs],
  ]);
}

@Command("showcase", { description: "help.showcase", aliases: ["demo"] })
class Showcase {
  @Arg("page", { type: "choice", values: Object.keys(pages), optional: true })
  page?: keyof typeof pages;

  @Run
  async run(ctx: CommandCtx) {
    await recordVisit(ctx);
    if (this.page) await pages[this.page](ctx);
    else home(ctx);
  }
}

@Addon({
  capabilities: [
    "events",
    "network",
    "messages",
    "ui",
    "storage",
    "timers",
    "services",
    "loom",
    "routing",
    "http",
  ],
  provides: { showcase: 1 },
  subscriptions: ["showcase.ping"],
  settings: { version: 1, defaults: { endpoint: "", packUrl: "", packSha1: "" } },
})
export default class ShowcaseAddon {}
