import {
  EventHandler,
  Events,
  Listener,
  type ChannelCtx,
  type EventCtx,
  type HttpCtx,
  type ServiceCtx,
} from "harness";
import { panel, type Action } from "./navigation";

const pack = "c806f115-81ac-445e-99b4-5f05721d9246";

export function network(ctx: EventCtx, back: Action) {
  panel(
    ctx,
    "network",
    [
      [
        "servers",
        "compass",
        (click) => {
          for (const server of click.network!.servers) {
            click.ui.message(
              click.lang("network.server", {
                server: server.id,
                count: server.players,
                capacity: server.capacity,
                tps: server.tps.toFixed(1),
              }),
            );
          }
        },
      ],
      [
        "players",
        "player_head",
        (click) => {
          const names = click.network!.players.map((player) => player.name + " · " + player.server);
          click.notify("info", "network.players", { players: names.join(", ") });
        },
      ],
      [
        "pulse",
        "bell",
        (click) =>
          click.ui.broadcast(
            { players: [click.player], server: click.server },
            { type: "action_bar", text: click.lang("network.pulse") },
            click.event_id,
          ),
      ],
      [
        "service",
        "comparator",
        (click) => click.services.call("showcase", 1, "players", {}, click.event_id),
      ],
      [
        "channel",
        "redstone",
        (click) => click.publish("showcase.ping", { server: click.server }, "showcase"),
      ],
      [
        "request",
        "spyglass",
        (click) => {
          const endpoint = click.config?.endpoint;
          if (typeof endpoint === "string" && endpoint) click.http.get(endpoint, "showcase");
          else click.notify("info", "network.endpoint");
        },
      ],
      [
        "pack",
        "chest",
        (click) => {
          const url = click.config?.packUrl;
          const sha1 = click.config?.packSha1;
          if (
            typeof url === "string" &&
            url &&
            typeof sha1 === "string" &&
            /^[0-9a-f]{40}$/i.test(sha1)
          ) {
            click.ui.pack({ id: pack, url, sha1, prompt: click.lang("network.prompt") });
          } else click.notify("info", "network.pack");
        },
      ],
      ["remove", "bucket", (click) => click.ui.removePack(pack)],
      [
        "travel",
        "ender_pearl",
        (click) => {
          const next = click.network!.servers.find(
            (server) => server.eligible && server.id !== click.server,
          );
          if (next) click.sender.transfer(next.id);
          else click.notify("warning", "network.unavailable");
        },
      ],
    ],
    back,
  );
}

@Listener
class NetworkEvents {
  @EventHandler(Events.Service, "players")
  service(ctx: ServiceCtx) {
    ctx.services.reply(ctx.network!.players.length);
  }

  @EventHandler(Events.ServiceReply, "players")
  reply(ctx: EventCtx<{ value: number }>) {
    ctx.notify("info", "network.reply", { count: ctx.args.value });
  }

  @EventHandler(Events.Channel, "showcase.ping")
  channel(ctx: ChannelCtx) {
    ctx.notify("info", "network.channel", { sender: ctx.args.sender });
  }

  @EventHandler(Events.BroadcastReceipt)
  receipt(ctx: EventCtx) {
    ctx.notify("success", "network.sent", { count: ctx.argument.split(" ")[1] });
  }

  @EventHandler(Events.HttpResult, "showcase")
  http(ctx: HttpCtx) {
    if ("error" in ctx.args) ctx.notify("warning", "network.error");
    else ctx.notify("info", "network.status", { status: ctx.args.status });
  }

  @EventHandler(Events.PackStatus)
  status(ctx: EventCtx) {
    if (ctx.argument.startsWith(pack)) ctx.notify("info", "network.status", { status: ctx.argument.split(" ")[1] });
  }
}
