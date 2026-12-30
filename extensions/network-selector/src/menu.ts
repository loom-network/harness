import { item } from "harness";
import type { EventCtx, Gui, Item, MenuCtx, Server, Text } from "harness";

const pageSize = 28;
const border: Item = { material: "gray_stained_glass_pane", name: " ", hide_tooltip: true };
const sorters = {
  name: (a: Server, b: Server) => a.id.localeCompare(b.id),
  players: (a: Server, b: Server) => b.players - a.players,
  load: (a: Server, b: Server) => a.p95 - b.p95,
};
type Order = keyof typeof sorters;
const nextOrder: Record<Order, Order> = { name: "players", players: "load", load: "name" };

interface View {
  page: number;
  query: string;
  order: Order;
  available: boolean;
  target?: string;
}

const views = new Map<string, View>();

export function open(ctx: EventCtx, query = "") {
  views.set(ctx.session, { page: 0, query: query.toLowerCase(), order: "name", available: false });
  refresh(ctx);
}

export function forget(session: string) {
  views.delete(session);
}

function state(server: Server, current: string) {
  if (server.id === current) return "state.connected";
  if (server.draining) return "state.maintenance";
  if (!server.ready) return "state.offline";
  return server.eligible ? "state.start" : "state.unavailable";
}

function serverIcon(ctx: EventCtx, server: Server): Item {
  const here = server.id === ctx.server;
  const icon = here ? "compass" : server.eligible ? "ender_pearl" : "barrier";
  const color = here ? "gold" : server.eligible ? "green" : "red";
  return {
    ...item(icon)
      .name({ text: server.id, color, italic: false })
      .glint(here)
      .lore(
        ctx.lang("menu.players", { count: server.players, capacity: server.capacity }),
        ctx.lang("menu.queue", { queued: server.queue, reserved: server.reserved }),
        ctx.lang("menu.load", { tps: server.tps.toFixed(1), mspt: server.mspt.toFixed(1) }),
        ctx.lang(state(server, ctx.server)),
      )
      .build(),
    data: { "network:server": server.id },
  };
}

function control(
  menu: Gui,
  slot: number,
  material: string,
  name: Text,
  click: (ctx: MenuCtx) => void,
) {
  menu.slot(slot, item(material).name(name).build(), click, 200);
}

function list(ctx: EventCtx, menu: Gui, view: View) {
  const servers = ctx
    .network!.servers.filter((server) => !view.available || server.eligible)
    .filter((server) =>
      [server.id, ...server.tags].some((value) => value.toLowerCase().includes(view.query)),
    )
    .sort(sorters[view.order]);
  const pages = Math.max(1, Math.ceil(servers.length / pageSize));
  view.page = Math.min(view.page, pages - 1);
  const start = view.page * pageSize;
  for (const [index, server] of servers.slice(start, start + pageSize).entries()) {
    const slot = 10 + index + 2 * Math.floor(index / 7);
    const select = (click: MenuCtx) => {
      view.target = server.id;
      refresh(click);
    };
    const enabled = server.eligible && server.id !== ctx.server;
    menu.slot(slot, serverIcon(ctx, server), enabled ? select : undefined);
  }

  if (view.page > 0) {
    control(menu, 45, "arrow", ctx.lang("menu.previous"), (click) => {
      view.page--;
      refresh(click);
    });
  }
  if (view.page + 1 < pages) {
    control(menu, 53, "arrow", ctx.lang("menu.next"), (click) => {
      view.page++;
      refresh(click);
    });
  }
  control(
    menu,
    47,
    "comparator",
    ctx.lang("menu.sort", { order: ctx.strings[`order.${view.order}`] }),
    (click) => {
      view.order = nextOrder[view.order];
      refresh(click);
    },
  );
  control(menu, 49, "paper", ctx.lang("menu.page", { page: view.page + 1, total: pages }), refresh);
  control(menu, 51, "hopper", ctx.lang(view.available ? "menu.available" : "menu.all"), (click) => {
    view.available = !view.available;
    refresh(click);
  });
  if (view.query) {
    control(menu, 4, "barrier", ctx.lang("menu.clear"), (click) => {
      view.query = "";
      refresh(click);
    });
  }
}

function confirm(ctx: EventCtx, menu: Gui, view: View, server: Server) {
  const back = (click: MenuCtx) => {
    view.target = undefined;
    refresh(click);
  };
  menu.back(back);
  menu.slot(
    4,
    item("paper")
      .name(ctx.lang("menu.confirm", { server: server.id }))
      .build(),
  );
  menu.slot(13, serverIcon(ctx, server));
  menu.slot(15, item("red_wool").name(ctx.lang("menu.back")).build(), back);
  menu.slot(11, item("lime_wool").name(ctx.lang("menu.connect")).build(), (click) => {
    const available = click.network!.servers.some(
      (candidate) => candidate.id === server.id && candidate.eligible,
    );
    if (!available) return back(click);
    forget(click.session);
    click.ui.close();
    click.sender.transfer(server.id);
  });
}

export function refresh(ctx: EventCtx) {
  const view = views.get(ctx.session);
  if (!view) return;
  const menu = ctx
    .gui({
      id: "network",
      title: ctx.lang("menu.title", { server: ctx.server }),
      rows: 6,
    })
    .border(border);
  const server = ctx.network!.servers.find(
    (candidate) => candidate.id === view.target && candidate.eligible,
  );
  if (server) {
    confirm(ctx, menu, view, server);
  } else {
    view.target = undefined;
    list(ctx, menu, view);
  }
  menu.open();
}
