import { z } from "zod";

const integer = z.number().int().nonnegative();
const count = z.array(integer);
const volume = z.object({ success: integer, failure: integer, buckets: count });
const server = z.object({
  id: z.string(), peak: integer, tps: z.number(), mspt: z.number(), p95: z.number(),
});

export const statisticsRange = z.enum(["1h", "24h"]);
export const statistics = z.object({
  time: integer,
  range: statisticsRange,
  step: integer.positive(),
  peak: integer.nullable(),
  boundsMs: z.array(z.number().nonnegative()),
  totals: z.object({ login: volume, transfer: volume, queue: count, addonTimeouts: integer }).nullable(),
  failures: z.array(z.object({ protocol: integer, server: z.string(), count: integer })),
  servers: z.array(server),
  points: z.array(z.object({ time: integer, players: integer, servers: z.array(server) })),
});

export type StatisticsRange = z.infer<typeof statisticsRange>;
export type Statistics = z.infer<typeof statistics>;

export function percentile(buckets: number[], bounds: number[], fraction: number) {
  const total = buckets.at(-1) ?? 0;
  if (!total) return "—";
  const rank = Math.ceil(total * fraction);
  const index = buckets.findIndex((count) => count >= rank);
  const bound = bounds[index];
  if (bound !== undefined) return `≤ ${duration(bound)}`;
  const last = bounds.at(-1);
  return last === undefined ? "—" : `> ${duration(last)}`;
}

function duration(ms: number) {
  return ms >= 1000 ? `${ms / 1000} s` : `${ms} ms`;
}
