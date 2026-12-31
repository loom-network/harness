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
export type ServerList = z.infer<typeof serverList>;
export type ListingRow = z.infer<typeof row>;
