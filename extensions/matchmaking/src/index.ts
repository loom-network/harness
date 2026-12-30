import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, Directory, EventCtx, Server, SuggestionCtx } from "harness";

type Entry = {
  session: string;
  target: string;
  requested: number;
  priority: number;
  bracket: number;
  offer?: { server: string; expires: number; attempt?: string };
};

const queue = new Map<string, Entry>();
const durations = new Map<string, number[]>();

function destinations(network: Directory, target: string) {
  const route = network.modes[target] ?? target;
  return network.groups[route] ?? [route];
}

function waiting(entry: Entry) {
  return [...queue.values()]
    .filter((other) => other.target === entry.target && other.bracket === entry.bracket)
    .sort((a, b) => b.priority - a.priority || a.requested - b.requested);
}

function status(ctx: CommandCtx) {
  const entry = queue.get(ctx.sender.id);
  if (!entry) {
    ctx.notify("info", "queue.empty");
    return 0;
  }
  const position = waiting(entry).indexOf(entry) + 1;
  const times = durations.get(entry.target);
  if (!times?.length) {
    ctx.notify("info", "queue.status", { target: entry.target, position });
  } else {
    const mean = times.reduce((sum, time) => sum + time, 0) / times.length;
    ctx.notify("info", "queue.eta", {
      target: entry.target,
      position,
      seconds: Math.ceil(position * mean),
    });
  }
  return 1;
}

function targets(_: string, ctx: SuggestionCtx) {
  const { servers, modes, groups } = ctx.network!;
  return [
    ...new Set([
      ...servers.map((server) => server.id),
      ...Object.keys(groups),
      ...Object.keys(modes),
    ]),
  ];
}

@Command("queue", { description: "help.status" })
class QueueStatus {
  @Run
  run(ctx: CommandCtx) {
    return status(ctx);
  }
}

@Command("queue join", { description: "help.join" })
class Join {
  @Arg("target", { suggest: targets })
  target!: string;

  @Arg("bracket", { type: "int", min: 0, max: 20, optional: true })
  bracket = 0;

  @Run
  run(ctx: CommandCtx) {
    if (queue.has(ctx.sender.id)) return status(ctx);
    const routes = destinations(ctx.network!, this.target);
    if (
      !routes.some(
        (id) => id !== ctx.server && ctx.network!.servers.some((server) => server.id === id),
      )
    ) {
      ctx.notify("warning", "queue.same");
      return 0;
    }
    queue.set(ctx.sender.id, {
      target: this.target,
      session: ctx.session,
      priority: ctx.sender.hasPermission("harness.queue.priority") ? 1 : 0,
      bracket: this.bracket,
      requested: ctx.now,
    });
    return status(ctx);
  }
}

@Command("queue leave", { description: "help.leave" })
class Leave {
  @Run
  run(ctx: CommandCtx) {
    if (!queue.delete(ctx.sender.id)) return status(ctx);
    ctx.notify("info", "queue.left");
  }
}

@Command("queue ready", { description: "help.ready" })
class Ready {
  @Run
  run(ctx: CommandCtx) {
    const offer = queue.get(ctx.sender.id)?.offer;
    if (!offer || ctx.now >= offer.expires) {
      ctx.notify("info", "queue.no_check");
      return 0;
    }
    offer.attempt = ctx.event_id;
    ctx.notify("progress", "queue.ready", { server: offer.server });
    return 1;
  }
}

function score(server: Server) {
  const occupancy = (server.players + server.reserved) / server.capacity;
  return server.p95 + server.overloaded_regions * 10 + occupancy * 20;
}

function choose(ctx: EventCtx, target: string) {
  const network = ctx.network!;
  const routes = destinations(network, target);
  return network.servers
    .filter((server) => server.eligible && server.id !== ctx.server && routes.includes(server.id))
    .sort((a, b) => score(a) - score(b))[0];
}

@Listener
class Matchmaking {
  @EventHandler(Events.Tick)
  tick(ctx: EventCtx) {
    const entry = queue.get(ctx.sender.id);
    if (!entry || entry.session !== ctx.session) return;
    const offer = entry.offer;
    if (offer?.attempt) {
      return { transfer: { id: offer.attempt, server: offer.server, committed: false } };
    }
    if (offer) {
      if (ctx.now >= offer.expires) {
        queue.delete(ctx.sender.id);
        ctx.sender.sendMessage(ctx.lang("queue.expired"));
      }
      return;
    }
    if (waiting(entry)[0] !== entry) return;
    const server = choose(ctx, entry.target);
    if (!server) return;
    entry.offer = { server: server.id, expires: ctx.now + 15 };
    ctx.sender.sendMessage(ctx.lang("queue.join", { server: server.id }));
  }

  @EventHandler(Events.TransferReady)
  commit(ctx: EventCtx) {
    const offer = queue.get(ctx.sender.id)?.offer;
    if (offer?.attempt === ctx.argument) {
      return { transfer: { id: ctx.argument, server: offer.server, committed: true } };
    }
  }

  @EventHandler(Events.TransferCancelled)
  retry(ctx: EventCtx) {
    const entry = queue.get(ctx.sender.id);
    if (!entry || entry.offer?.attempt !== ctx.argument) return;
    entry.offer = undefined;
    ctx.notify("warning", "queue.retry");
  }

  @EventHandler(Events.Switched)
  switched(ctx: EventCtx) {
    const entry = queue.get(ctx.sender.id);
    if (!entry || entry.session !== ctx.session) return;
    queue.delete(ctx.sender.id);
    if (entry.offer?.server !== ctx.server) return;
    const times = durations.get(entry.target) ?? [];
    times.push(Math.max(1, ctx.now - entry.requested));
    durations.set(entry.target, times.slice(-20));
  }

  @EventHandler(Events.Disconnect)
  disconnect(ctx: EventCtx) {
    if (queue.get(ctx.sender.id)?.session === ctx.session) queue.delete(ctx.sender.id);
  }
}

@Addon({ capabilities: ["events", "groups", "ui", "network"] })
export default class MatchmakingAddon {}
