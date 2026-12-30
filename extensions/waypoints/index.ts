import { Addon, Arg, Command, EventHandler, Events, Listener, Run } from "harness";
import type { CommandCtx, EventCtx } from "harness";

import { key, names, owner, Place, type Scope } from "./places";

type WorldResult = { value: Place } | { error: string };

const transfers = new Map<string, Place>();
const permission = "harness.warps.manage";
function save(ctx: CommandCtx, scope: Scope, name: string) {
  name = name.toLowerCase();
  if (!/^[a-z0-9_-]{1,24}$/.test(name)) {
    ctx.notify("warning", "waypoint.name");
    return 0;
  }
  ctx.ui.world(`save/${scope}/${name}`, { type: "snapshot" });
  return 1;
}

function teleport(ctx: EventCtx, place: Place) {
  ctx.ui.world("travel", {
    type: "teleport",
    dimension: place.dimension,
    position: place.position,
  });
}

async function travel(ctx: CommandCtx, scope: Scope, name: string) {
  const place = await ctx.db(Place).findById(key(scope, ctx.player, name));
  if (!place) {
    ctx.notify("warning", "waypoint.unknown");
    return 0;
  }
  if (place.server === ctx.server) {
    teleport(ctx, place);
    return 1;
  }
  if (!ctx.network!.servers.some((server) => server.id === place.server && server.eligible)) {
    ctx.notify("warning", "waypoint.unavailable");
    return 0;
  }
  transfers.set(ctx.session, place);
  ctx.sender.transfer(place.server);
  return 1;
}

async function remove(ctx: CommandCtx, scope: Scope, name: string) {
  name = name.toLowerCase();
  const db = ctx.db(Place);
  const id = key(scope, ctx.player, name);
  if (!(await db.findById(id))) {
    ctx.notify("warning", "waypoint.unknown");
    return 0;
  }
  db.delete(id);
  ctx.notify("success", "waypoint.deleted", { name });
  return 1;
}

@Command("sethome", { description: "help.sethome" })
class SetHome {
  @Arg("name", { optional: true })
  name = "default";

  @Run
  run(ctx: CommandCtx) {
    return save(ctx, "player", this.name);
  }
}

@Command("home", { description: "help.home" })
class Home {
  @Arg("name", { optional: true, suggest: names("player") })
  name = "default";

  @Run
  run(ctx: CommandCtx) {
    return travel(ctx, "player", this.name);
  }
}

@Command("delhome", { description: "help.delhome" })
class DeleteHome {
  @Arg("name", { suggest: names("player") })
  name!: string;

  @Run
  run(ctx: CommandCtx) {
    return remove(ctx, "player", this.name);
  }
}

@Command("setwarp", { permission, description: "help.setwarp" })
class SetWarp {
  @Arg("name")
  name!: string;

  @Run
  run(ctx: CommandCtx) {
    return save(ctx, "network", this.name);
  }
}

@Command("warp", { description: "help.warp" })
class Warp {
  @Arg("name", { suggest: names("network") })
  name!: string;

  @Run
  run(ctx: CommandCtx) {
    return travel(ctx, "network", this.name);
  }
}

@Command("delwarp", { permission, description: "help.delwarp" })
class DeleteWarp {
  @Arg("name", { suggest: names("network") })
  name!: string;

  @Run
  run(ctx: CommandCtx) {
    return remove(ctx, "network", this.name);
  }
}

@Listener
class TravelListener {
  @EventHandler(Events.WorldResult)
  result(ctx: EventCtx<WorldResult>) {
    if ("error" in ctx.args) {
      ctx.notify("error", "waypoint.failed");
      return;
    }
    if (ctx.argument === "travel") {
      ctx.notify("success", "waypoint.arrived");
      return;
    }
    const [, scope, name] = ctx.argument.split("/");
    if (scope !== "network" && scope !== "player") return;
    const { dimension, position } = ctx.args.value;
    const db = ctx.db(Place);
    db.save(
      db.create({
        id: key(scope, ctx.player, name),
        owner: owner(scope, ctx.player),
        name,
        server: ctx.server,
        dimension,
        position,
      }),
    );
    ctx.notify("success", "waypoint.saved", { name });
  }

  @EventHandler(Events.Switched)
  switched(ctx: EventCtx) {
    const place = transfers.get(ctx.session);
    transfers.delete(ctx.session);
    if (place?.server === ctx.server) teleport(ctx, place);
  }

  @EventHandler(Events.Disconnect)
  @EventHandler(Events.TransferFailed)
  clear(ctx: EventCtx) {
    transfers.delete(ctx.session);
  }
}

@Addon({ capabilities: ["events", "storage", "network", "loom", "routing"] })
export default class Waypoints {}
