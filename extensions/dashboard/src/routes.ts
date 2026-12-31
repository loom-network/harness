import type { WebCtx, WebOperation, WebRead, WebRequest } from "harness";
import { issue, logout, poll, revoke, session, sessions, viewer } from "./auth";
import { audit, history, inspect, players, profile, records } from "./events";
import { incidents } from "./incidents";
import { addonPage } from "./pages";
import { statistics } from "./statistics/index";

const uuid = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i;

function snapshot(ctx: WebCtx) {
  const metrics = ctx.args.metrics!;
  const time = Date.now();
  const { revision, lobby, draining, servers, players, addons } = metrics;
  ctx.ui.respond({ body: { time, revision, lobby, draining, servers, players, addons, history } });
}

function operation(body: WebRequest["body"]): WebOperation | undefined {
  if (!body || typeof body !== "object" || Array.isArray(body)) return;
  const { type, server } = body;
  if ((type === "drain" || type === "reopen") && typeof server === "string")
    return { type, server };
  if (type === "restart-managed" && typeof server === "string" &&
      typeof body.boot === "string" && uuid.test(body.boot)) {
    return { type, server, boot: body.boot };
  }
  if (
    type === "evacuate" &&
    typeof server === "string" &&
    typeof body.target === "string" &&
    typeof body.limit === "number"
  ) {
    return { type, server, target: body.target, limit: body.limit };
  }
  if (type === "proxy-drain" || type === "proxy-reopen" || type === "reload") return { type };
}

function read(path: string): WebRead | undefined {
  const [group, addon, id] = path.split("/");
  if (path === "routing") return { type: "routing-traces" };
  if (group === "routing" && addon && !id && uuid.test(addon)) return { type: "routing-trace", id: addon };
  if (path === "pages" || path === "addons") return { type: path };
  if ((group === "regions" || group === "maintenance") && addon && !id)
    return { type: group, server: addon };
  if (group === "pages" && addon && id) return { type: "page", addon, id };
}

function settings(ctx: WebCtx) {
  const body = ctx.args.body;
  if (!body || typeof body !== "object" || Array.isArray(body)) return;
  const { name, revision, changes, apply } = body;
  if (typeof name !== "string" || typeof revision !== "number") return;
  if (ctx.args.path === "rollback") {
    return ctx.ui.respond({ body: null, operation: { type: "rollback", name, revision } });
  }
  if (
    changes &&
    typeof changes === "object" &&
    !Array.isArray(changes) &&
    typeof apply === "boolean"
  ) {
    ctx.ui.respond({ body: null, operation: { type: "settings", name, revision, changes, apply } });
  } else {
    ctx.ui.respond({ status: 400, body: { message: "Invalid settings." } });
  }
}

export async function request(ctx: WebCtx) {
  const { method, path, preview, authenticated } = ctx.args;
  const route = method + " " + path;
  if (route === "POST device") return issue(ctx);
  if (route === "POST poll") return poll(ctx);
  if (route === "POST logout") return logout(ctx);
  if (route === "GET preview" && preview) return snapshot(ctx);
  const account = session(ctx);
  if (!account) {
    if (route === "GET session") return ctx.ui.respond({ body: null });
    return ctx.ui.respond({ status: 401, body: { message: "Link your browser to continue." } });
  }
  const historyId = route.match(/^GET history\/([a-f0-9-]{36})$/i)?.[1];
  const playerId = route.match(/^GET inspect\/([a-f0-9-]{36})$/i)?.[1];
  if (!authenticated) {
    const player = playerId ? await profile(ctx, playerId) : undefined;
    const inspect = playerId ? { id: playerId, previous: player?.server } : undefined;
    return ctx.ui.respond({
      authenticate: {
        id: account.id,
        name: account.name,
        server: account.server,
        history: historyId,
        inspect,
      },
    });
  }
  if (route === "GET session") return ctx.ui.respond({ body: viewer(ctx, account) });
  if (route === "GET snapshot") return snapshot(ctx);
  if (historyId) return ctx.ui.respond({ body: ctx.args.metrics!.transfers });
  if (playerId) return inspect(ctx, playerId);
  if (route === "GET players") return players(ctx);
  if (route === "GET incidents") return incidents(ctx);
  if (route === "GET statistics/1h") return statistics(ctx, "1h");
  if (route === "GET statistics/24h") return statistics(ctx, "24h");
  if (method === "GET") {
    if (addonPage(ctx)) return;
    const query = read(path);
    if (query) return ctx.ui.respond({ body: null, read: query });
  }
  if (!ctx.sender.hasPermission("harness.dashboard.manage")) {
    return ctx.ui.respond({ status: 403, body: { message: "Management permission is required." } });
  }
  if (route === "GET audit") return records(ctx);
  if (route === "GET server-list") return ctx.ui.respond({ body: null, read: { type: "server-list" } });
  if (route === "POST server-list" || route === "POST server-list/preview") {
    const body = ctx.args.body;
    if (body && typeof body === "object" && !Array.isArray(body) && typeof body.revision === "number"
      && body.settings && typeof body.settings === "object" && !Array.isArray(body.settings)) {
      const operation: WebOperation = { type: "server-list", revision: body.revision, settings: body.settings };
      if (route === "POST server-list/preview") operation.apply = false;
      return ctx.ui.respond({ body: null, operation });
    }
    return ctx.ui.respond({ status: 400, body: { message: "Invalid server list settings." } });
  }
  if (route === "GET sessions") return ctx.ui.respond({ body: sessions(ctx) });
  if (route === "POST settings" || route === "POST rollback") return settings(ctx);
  if (route === "POST revoke") {
    const body = ctx.args.body;
    const id = body && typeof body === "object" && !Array.isArray(body) ? body.id : null;
    if (typeof id !== "string" || !/^[a-f0-9-]{36}$/i.test(id)) {
      return ctx.ui.respond({ status: 400, body: { message: "Invalid session reference." } });
    }
    const success = revoke(ctx, id);
    audit(ctx, "revoke", id, success);
    return ctx.ui.respond(
      success ? { body: null } : { status: 404, body: { message: "Session no longer exists." } },
    );
  }
  if (route === "POST action") {
    const action = operation(ctx.args.body);
    if (action) return ctx.ui.respond({ body: null, operation: action });
  }
  ctx.ui.respond({ status: 404, body: { message: "Unknown dashboard route." } });
}
