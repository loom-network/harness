import type { WebCtx } from "harness";
import { discoverViews } from "../views";

const pages = discoverViews();

export function addonPage(ctx: WebCtx) {
  const parts = ctx.args.path.split("/");
  if (parts[0] !== "views") return false;
  const available = pages.filter((page) =>
    ctx.args.metrics?.services?.[page.service] === page.version && ctx.sender.hasPermission(page.permission));
  if (parts.length === 1) {
    ctx.ui.respond({ body: available.map(({ addon, id, title }) => ({ addon, id, title, kind: "react" })) });
    return true;
  }
  const page = parts.length === 3 && available.find(({ addon, id }) => addon === parts[1] && id === parts[2]);
  if (!page) {
    ctx.ui.respond({ status: 404, body: { message: "This addon page is unavailable." } });
    return true;
  }
  const { service, version, method } = page;
  ctx.ui.respond({ body: null, read: { type: "service", service, version, method, data: null } });
  return true;
}
