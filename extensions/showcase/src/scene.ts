import { EventHandler, Events, Listener, type EventCtx, type Display } from "harness";

type Position = [number, number, number];
type Snapshot = {
  position: Position;
  dimension: string;
  region: number;
  health: number;
  held: string;
};
type WorldResult = { value: Snapshot | (string | { type: string })[] | string } | { error: string };
const identifiers = ["guide", "label", "gem", "block"];
const bar = "1d10449e-bc3c-48c3-89dc-42afa409d938";

function display(ctx: EventCtx, position: Position) {
  const [x, y, z] = position;
  const skin = ctx.network?.players.find((player) => player.id === ctx.player)?.skin;
  const objects: Display[] = [
    {
      id: "guide",
      position: [x - 1.4, y, z + 2.5],
      content: {
        type: "npc",
        npc: {
          name: "Guide",
          yaw: 180,
          skin: skin?.texture,
          signature: skin?.signature,
          equipment: { 0: { material: "lantern" } },
        },
      },
    },
    {
      id: "label",
      position: [x, y + 2.3, z + 2.5],
      billboard: 3,
      hitbox: [2, 0.6],
      content: { type: "text", text: ctx.lang("scene.label") },
    },
    {
      id: "gem",
      position: [x, y + 1.1, z + 2.5],
      billboard: 3,
      hitbox: [0.8, 0.9],
      content: { type: "item", item: { material: "amethyst_shard", glint: true } },
    },
    {
      id: "block",
      position: [x + 0.8, y + 0.5, z + 2.5],
      scale: [0.6, 0.6, 0.6],
      hitbox: [0.7, 0.7],
      content: { type: "block", state: 1 },
    },
  ];
  for (const object of objects) ctx.ui.display(object);
  ctx.ui.effect({
    type: "particle",
    name: "heart",
    position: [x, y + 1.7, z + 2.5],
    count: 8,
    spread: [0.8, 0.2, 0.3],
  });
  ctx.ui.schedule("scene", 30000);
  ctx.notify("info", "scene.ready");
}

export function scene(ctx: EventCtx) {
  ctx.ui.close();
  ctx.ui.world("scene", { type: "snapshot" });
}

export function hud(ctx: EventCtx) {
  ctx.ui.close();
  ctx.ui.tab(ctx.lang("hud.title"), ctx.lang("hud.footer", { server: ctx.server }));
  ctx.ui.sidebar(ctx.lang("hud.title"), [
    ctx.lang("hud.name", { player: ctx.name }),
    ctx.lang("hud.footer", { server: ctx.server }),
    ctx.lang("hud.players", { count: ctx.network!.players.length }),
  ]);
  ctx.ui.title(ctx.lang("hud.title"), ctx.lang("hud.subtitle"), {
    fade_in: 5,
    stay: 40,
    fade_out: 10,
  });
  ctx.ui.actionBar(ctx.lang("hud.action"));
  ctx.ui.bossBar(bar, ctx.lang("hud.title"), 1, { color: 3, divisions: 1 });
  ctx.ui.sound("block.note_block.pling", { volume: 0.6, pitch: 1.2 });
  ctx.ui.effect({ type: "screen_effect", name: "NightVision", duration: 200 });
  ctx.ui.schedule("hud", 1000, { end: ctx.now + 10 }, 1000);
}

function hide(ctx: EventCtx) {
  for (const id of identifiers) ctx.ui.hideDisplay(id);
  ctx.ui.cancelTimer("scene");
}

function clearHud(ctx: EventCtx) {
  ctx.ui.cancelTimer("hud");
  ctx.ui.clearSidebar();
  ctx.ui.removeBossBar(bar);
  ctx.ui.tab("", "");
  ctx.ui.effect({ type: "clear_title" });
  ctx.ui.effect({ type: "stop_sound", name: "block.note_block.pling" });
}

export function clear(ctx: EventCtx) {
  hide(ctx);
  clearHud(ctx);
  ctx.ui.close();
  ctx.ui.cancelForm();
  ctx.notify("info", "scene.cleared");
}

@Listener
class Visuals {
  @EventHandler(Events.DisplayClick)
  click(ctx: EventCtx<{ action: string }>) {
    ctx.notify("success", "scene.clicked", { target: ctx.argument, action: ctx.args.action });
    ctx.ui.hideDisplay(ctx.argument);
    ctx.sender.playSound("block.amethyst_block.chime");
  }

  @EventHandler(Events.Timer, "scene")
  expire(ctx: EventCtx) {
    hide(ctx);
  }

  @EventHandler(Events.Timer, "hud")
  progress(ctx: EventCtx<{ end: number }>) {
    const remaining = Math.min(10, ctx.args.end - ctx.now);
    if (remaining <= 0) clearHud(ctx);
    else ctx.ui.bossBar(bar, ctx.lang("hud.title"), remaining / 10, { color: 3, divisions: 1 });
  }

  @EventHandler(Events.WorldResult)
  result(ctx: EventCtx<WorldResult>) {
    if ("error" in ctx.args) {
      ctx.notify("warning", "world.error", { reason: ctx.args.error });
      return;
    }
    const data = ctx.args.value;
    if (ctx.argument === "scene") {
      display(ctx, (data as Snapshot).position);
    } else if (ctx.argument === "snapshot") {
      const { position, dimension, region, health, held } = data as Snapshot;
      ctx.notify("info", "world.position", {
        dimension,
        region,
        health,
        held,
        position: position.map((value) => value.toFixed(1)).join(", "),
      });
    } else if (Array.isArray(data)) {
      ctx.notify("info", "world.list", {
        count: data.length,
        value: data
          .slice(0, 6)
          .map((entry) =>
            typeof entry === "string" ? entry : (entry.type ?? JSON.stringify(entry)),
          )
          .join(" · "),
      });
    } else ctx.notify("info", "world.block", { name: String(data) });
  }
}
