import { z } from "zod";
import { action, device, routingTrace, snapshot, traceSummary, transfer, viewer, type Action } from "./contract";
import * as ops from "./lib/operations";
import { statistics, statisticsRange, type StatisticsRange } from "./lib/statistics";
import { serverList, serverListPreview, type ServerList } from "./lib/server-list";

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly field?: string,
  ) {
    super(message);
  }
}

async function request<T>(path: string, schema: z.ZodType<T>, body?: unknown, signal?: AbortSignal): Promise<T> {
  const response = await fetch("/api/" + path, {
    method: body === undefined ? "GET" : "POST",
    credentials: "same-origin",
    cache: "no-store",
    headers: body === undefined ? {} : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal,
  });
  if (!response.ok) {
    const error = z
      .object({ message: z.string(), field: z.string().optional() })
      .safeParse(await response.json().catch(() => null));
    throw new ApiError(
      response.status,
      error.data?.message || "Dashboard request failed.",
      error.data?.field,
    );
  }
  const result = schema.safeParse(await response.json());
  if (!result.success) throw new Error("Harness returned an unexpected response.");
  return result.data;
}

function segment(value: string) {
  if (!value || value === "." || value === "..") throw new Error("Invalid dashboard path.");
  return encodeURIComponent(value);
}

export const api = {
  session: () => request("session", viewer.nullable()),
  device: () => request("device", device, {}),
  poll: (secret: string) => request("poll", viewer.nullable(), { secret }),
  logout: async () => {
    await request("logout", z.null(), {});
  },
  preview: () => request("preview", snapshot),
  snapshot: () => request("snapshot", snapshot),
  history: (id: string) => request("history/" + z.uuid().parse(id), z.array(transfer)),
  routing: () => request("routing", z.array(traceSummary)),
  trace: (id: string) => request("routing/" + z.uuid().parse(id), routingTrace),
  statistics: (range: StatisticsRange) => request("statistics/" + statisticsRange.parse(range), statistics),
  serverList: () => request("server-list", serverList),
  saveServerList: (value: ServerList) => request("server-list", serverList, serverList.parse(value)),
  previewServerList: (value: ServerList, signal: AbortSignal) =>
    request("server-list/preview", serverListPreview, serverList.parse(value), signal),
  action: async (value: Action) => {
    await request("action", z.null(), action.parse(value));
  },
  players: () => request("players", z.array(ops.knownPlayer)),
  inspect: (id: string) => request("inspect/" + z.uuid().parse(id), ops.inspection),
  regions: (server: string) => request("regions/" + segment(server), ops.telemetry),
  maintenance: (server: string) => request("maintenance/" + segment(server), ops.maintenance),
  restart: (value: z.infer<typeof ops.restart>) =>
    request("action", z.object({ boot: z.uuid() }), ops.restart.parse(value)),
  evacuate: (value: z.infer<typeof ops.evacuation>) =>
    request("action", ops.queued, ops.evacuation.parse(value)),
  addons: () => request("addons", z.array(ops.manifest)),
  settings: (value: z.infer<typeof ops.edit>) =>
    request("settings", ops.diff, ops.edit.parse(value)),
  rollback: (value: z.infer<typeof ops.revision>) =>
    request("rollback", z.null(), ops.revision.parse(value)),
  pages: async () => {
    const [tables, views] = await Promise.all([
      request("pages", z.array(ops.pageLink)),
      request("views", z.array(ops.pageLink)),
    ]);
    return [...new Map([...tables, ...views].map((link) => [link.addon + "/" + link.id, link])).values()];
  },
  page: async ({ addon, id, kind, title }: ops.PageLink) => {
    const path = segment(addon) + "/" + segment(id);
    if (kind === "react") {
      return { kind, title, data: await request("views/" + path, z.json()) };
    }
    return request("pages/" + path, ops.page);
  },
  incidents: () => request("incidents", z.array(ops.incident)),
  audit: () => request("audit", z.array(ops.audit)),
  sessions: () => request("sessions", z.array(ops.session)),
  revoke: (id: string) => request("revoke", z.null(), { id: z.uuid().parse(id) }),
};
