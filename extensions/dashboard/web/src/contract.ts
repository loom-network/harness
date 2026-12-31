import { z } from "zod";

const number = z.number().finite();
const integer = number.int().nonnegative();
const id = z.uuid();
export const viewer = z.object({ id, name: z.string(), expiresAt: integer, manage: z.boolean() });
export const device = z.object({
  code: z.string().regex(/^[A-Z0-9]{4}-[A-Z0-9]{4}$/),
  secret: z.string().length(64),
  expiresAt: integer,
});
export const server = z.object({
  id: z.string(), ready: z.boolean(), draining: z.boolean(), players: integer,
  capacity: integer, reserved: integer, tps: number, mspt: number, p95: number,
  workers: integer, queue: integer, overloaded: integer,
});
export const player = z.object({
  id, name: z.string(), server: z.string(), region: number, queue: integer,
});
export const addon = z.object({
  name: z.string(), calls: integer, failed: integer, avgUs: number, maxUs: number,
});
export const transfer = z.object({
  traceId: id.optional(), protocol: integer.nullish(),
  time: integer, kind: z.string(), source: z.string(), destination: z.string(),
  success: z.boolean(), elapsedMs: number,
});
export const traceSummary = transfer.extend({ traceId: id });
export const routingTrace = traceSummary.extend({
  revision: integer, requested: z.string(), routes: z.array(z.string()), reason: z.string().optional(),
  recoveredFrom: id.nullable(), omittedEvents: integer,
  candidates: z.array(z.object({ server: z.string(), tier: integer, eligibility: z.string(), score: number.optional() })),
  attempts: z.array(z.object({ server: z.string(), stage: z.string(), outcome: z.string() })),
  stages: z.array(z.object({ name: z.string(), ms: number })),
});
export const sample = z.object({
  time: integer, server: z.string(), players: integer, tps: number, mspt: number,
});
export const snapshot = z.object({
  time: integer, revision: integer, lobby: z.string(), draining: z.boolean(),
  servers: z.array(server), players: z.array(player), addons: z.array(addon),
  history: z.array(sample),
});
export const action = z.union([
  z.object({ type: z.enum(["drain", "reopen"]), server: z.string().min(1) }).strict(),
  z.object({ type: z.enum(["proxy-drain", "proxy-reopen", "reload"]) }).strict(),
]);

export type Viewer = z.infer<typeof viewer>;
export type Device = z.infer<typeof device>;
export type Server = z.infer<typeof server>;
export type Player = z.infer<typeof player>;
export type Addon = z.infer<typeof addon>;
export type Transfer = z.infer<typeof transfer>;
export type TraceSummary = z.infer<typeof traceSummary>;
export type RoutingTrace = z.infer<typeof routingTrace>;
export type Sample = z.infer<typeof sample>;
export type Snapshot = z.infer<typeof snapshot>;
export type Action = z.infer<typeof action>;
