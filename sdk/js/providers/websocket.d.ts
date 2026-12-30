import type { Feedback, Json } from "harness";

export function socket(
  url: string,
  implementation?: typeof WebSocket,
): {
  send(value: Json): Promise<void>;
  drain(): Json[];
  close(): void;
};
export function discordWebhook(reply: Feedback, endpoint: string, content: string): void;
