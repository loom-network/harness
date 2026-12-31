import { z } from "zod";

const count = z.number().int().min(0).max(2147483647);
const column = z.string().max(128);
const row = z.object({ left: column, center: column, right: column });
export const serverListSettings = z.object({
  motd: z.array(row).max(2),
  playerList: z.array(row).max(12),
  online: count.nullable(),
  max: count.nullable(),
});

export const serverList = z.object({ revision: z.number().int().nonnegative(), settings: serverListSettings });
const span = z.object({
  text: z.string(), pixels: count, color: z.string().optional(), bold: z.boolean(), italic: z.boolean(),
  underlined: z.boolean(), strikethrough: z.boolean(), obfuscated: z.boolean(),
});
export const serverListPreview = z.object({
  motd: z.array(z.array(span)).max(2), sample: z.array(z.array(span)).max(12),
  motdWidth: count.positive(), sampleWidth: count.positive(), online: count, max: count,
});
export type ServerList = z.infer<typeof serverList>;
export type ListingRow = z.infer<typeof row>;
export type ListingPreview = z.infer<typeof serverListPreview>;
