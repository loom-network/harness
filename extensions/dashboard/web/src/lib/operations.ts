import { z } from "zod";

export const maintenance = z.object({
  boot: z.uuid(),
  ready: z.boolean(),
  draining: z.boolean(),
  players: z.number().nonnegative(),
  reserved: z.number().nonnegative(),
  managed: z.boolean(),
});

export const restart = z.object({
  type: z.literal("restart-managed"),
  server: z.string(),
  boot: z.uuid(),
});
import { player, transfer } from "@/contract";

const text = z.string();
const count = z.number().int().nonnegative();
const labels = z.array(text);
const settings = z.record(text, z.json());

export const knownPlayer = player.extend({ online: z.boolean(), lastSeen: count });
export const inspection = z.object({
  online: z.boolean(),
  operator: z.boolean(),
  server: text,
  permissions: labels,
  transfers: z.array(transfer),
  denials: z.array(
    z.object({
      time: count,
      command: text,
      reason: text,
      permission: text,
      server: text,
    }),
  ),
});

const chunk = z.object({
  x: z.int(),
  z: z.int(),
  entities: count,
  players: count,
  types: z.record(text, count),
});
const region = z.object({
  id: text,
  dimension: text,
  mspt: z.number(),
  players: count,
  workers: z.number(),
  workerMs: z.number(),
  entities: count,
  chunks: z.array(chunk),
  chunkCount: count,
});
export const telemetry = z.object({
  server: text,
  time: count,
  regions: z.array(region),
});
export const evacuation = z.object({
  type: z.literal("evacuate"),
  server: text.min(1),
  target: text.min(1),
  limit: z.int().min(1).max(16),
});
export const queued = z.object({ queued: count, remaining: count });

export const manifest = z.object({
  name: text,
  commands: labels,
  permissions: labels,
  requires: labels,
  provides: labels,
  dependencies: labels,
  settings,
  editable: labels,
  revision: count,
  rollbackAvailable: z.boolean(),
});
export const revision = z.object({ name: text.min(1), revision: count });
export const edit = revision.extend({ changes: settings, apply: z.boolean() });
export const diff = z.object({ before: settings, after: settings, revision: count });
export const pageLink = z.object({ addon: text, id: text, title: text, kind: z.literal("react").optional() });
export const page = z.object({
  title: text,
  columns: labels,
  rows: z.array(z.array(z.union([text, z.number(), z.boolean(), z.null()]))),
});

export const incident = z.object({
  traceId: z.uuid().nullish(),
  id: text,
  time: count,
  kind: z.enum(["tps", "transfer", "addon"]),
  server: text,
  player: text,
  detail: text,
  resolvedAt: count.nullable(),
  events: z.array(z.object({ time: count, detail: text })),
});
export const audit = z.object({
  time: count,
  actor: text,
  permission: text,
  action: text,
  target: text,
  success: z.boolean(),
});
export const session = z.object({
  id: z.uuid(),
  name: text,
  createdAt: count,
  expiresAt: count,
  current: z.boolean(),
});

export type KnownPlayer = z.infer<typeof knownPlayer>;
export type Inspection = z.infer<typeof inspection>;
export type Region = z.infer<typeof region>;
export type Chunk = z.infer<typeof chunk>;
export type Manifest = z.infer<typeof manifest>;
export type Settings = z.infer<typeof settings>;
export type Diff = z.infer<typeof diff>;
export type PageLink = z.infer<typeof pageLink>;
export type TablePage = z.infer<typeof page>;
export type Incident = z.infer<typeof incident>;
export type Audit = z.infer<typeof audit>;
export type Session = z.infer<typeof session>;
