import { createHash, randomBytes, randomInt, randomUUID } from "node:crypto";
import type { CommandCtx, WebCtx } from "harness";

const alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const lifetime = 12 * 60 * 60;
type Account = {
  id: string;
  name: string;
  server: string;
  expiresAt: number;
  sessionId?: string;
  createdAt?: number;
};
type Pending = { code: string; expiresAt: number; account?: Account };
const pending = new Map<string, Pending>();
const requests: number[] = [];

function digest(value: string) {
  return createHash("sha256").update(value).digest("hex");
}

function randomToken() {
  return randomBytes(32).toString("hex");
}

function newCode() {
  const characters = Array.from({ length: 8 }, () => alphabet[randomInt(alphabet.length)]);
  return characters.slice(0, 4).join("") + "-" + characters.slice(4).join("");
}

export function issue(ctx: WebCtx) {
  const time = Date.now();
  for (const [key, device] of pending) {
    if (device.expiresAt <= time) pending.delete(key);
  }
  while (requests.length && requests[0] < time - 60_000) requests.shift();
  if (requests.length >= 12 || pending.size >= 64) {
    return ctx.ui.respond({
      status: 429,
      body: { message: "Wait a minute before requesting a new code." },
    });
  }
  requests.push(time);
  const code = newCode();
  const secret = randomToken();
  const expiresAt = time + 300_000;
  pending.set(digest(secret), { code, expiresAt });
  ctx.ui.respond({ body: { code, secret, expiresAt } });
}

export function approve(ctx: CommandCtx, code: string) {
  if (
    !ctx.sender.hasPermission("harness.dashboard.view") &&
    !ctx.sender.hasPermission("harness.dashboard.manage")
  ) {
    ctx.notify("error", "device.denied");
    return 0;
  }
  const device = Array.from(pending.values()).find(
    (entry) => entry.code === code.toUpperCase() && entry.expiresAt > Date.now() && !entry.account,
  );
  if (!device) {
    ctx.notify("error", "device.invalid");
    return 0;
  }
  device.account = {
    id: ctx.player,
    name: ctx.name,
    server: ctx.server,
    expiresAt: Date.now() + lifetime * 1000,
  };
  ctx.notify("success", "device.approved");
  return 1;
}

export function poll(ctx: WebCtx) {
  const body = ctx.args.body;
  const secret = body && typeof body === "object" && !Array.isArray(body) ? body.secret : null;
  const key = typeof secret === "string" && /^[0-9a-f]{64}$/.test(secret) ? digest(secret) : "";
  const device = pending.get(key);
  if (!device || device.expiresAt <= Date.now()) {
    return ctx.ui.respond({ status: 410, body: { message: "Request a new code to continue." } });
  }
  const account = device.account;
  if (!account) return ctx.ui.respond({ body: null });
  if (!ctx.args.authenticated) {
    return ctx.ui.respond({
      authenticate: { id: account.id, name: account.name, server: account.server },
    });
  }
  const token = randomToken();
  const store = ctx.store("network");
  for (const key of store.keys("session.")) {
    const account = store.get<Account>(key);
    if (account && account.expiresAt <= Date.now()) store.delete(key);
  }
  if (
    store.keys("session.").filter((name) => store.get<Account>(name)!.expiresAt > Date.now())
      .length >= 64
  ) {
    return ctx.ui.respond({ status: 429, body: { message: "Sign out of another browser first." } });
  }
  pending.delete(key);
  if (ctx.args.token) store.delete("session." + digest(ctx.args.token));
  account.createdAt = Date.now();
  account.sessionId = randomUUID();
  store.set("session." + digest(token), account, lifetime);
  ctx.ui.respond({ body: viewer(ctx, account), token, expiresIn: lifetime });
}

export function session(ctx: WebCtx) {
  const token = ctx.args.token;
  if (!token) return undefined;
  const account = ctx.store("network").get<Account>("session." + digest(token));
  return account && account.expiresAt > Date.now() ? account : undefined;
}

export function logout(ctx: WebCtx) {
  if (ctx.args.token) ctx.store("network").delete("session." + digest(ctx.args.token));
  ctx.ui.respond({ body: null, token: "", expiresIn: 0 });
}

export function sessions(ctx: WebCtx) {
  const store = ctx.store("network");
  const current = "session." + digest(ctx.args.token!);
  return store
    .keys("session.")
    .filter((key) => store.get<Account>(key)!.expiresAt > Date.now())
    .map((key) => {
      const account = store.get<Account>(key)!;
      // Older accounts have no public reference. Assign one without exposing the digest.
      if (!account.sessionId) {
        account.sessionId = randomUUID();
        account.createdAt = account.expiresAt - lifetime * 1000;
        store.set(key, account, Math.max(1, Math.ceil((account.expiresAt - Date.now()) / 1000)));
      }
      return {
        id: account.sessionId,
        name: account.name,
        createdAt: account.createdAt!,
        expiresAt: account.expiresAt,
        current: key === current,
      };
    })
    .sort((a, b) => b.createdAt - a.createdAt);
}

export function revoke(ctx: WebCtx, id: string) {
  const store = ctx.store("network");
  const key = store.keys("session.").find((name) => store.get<Account>(name)?.sessionId === id);
  if (!key) return false;
  store.delete(key);
  return true;
}

export function viewer(ctx: WebCtx, account: Account) {
  return {
    id: account.id,
    name: account.name,
    expiresAt: account.expiresAt,
    manage: ctx.sender.hasPermission("harness.dashboard.manage"),
  };
}
