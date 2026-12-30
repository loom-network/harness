/** An opt-in Node transport bound to one addon-owned connection. */
export function socket(url, WebSocketImpl = globalThis.WebSocket) {
  const address = new URL(url);
  if (
    address.protocol !== "wss:" &&
    !(address.protocol === "ws:" && address.hostname === "127.0.0.1")
  ) {
    throw new Error("Expected a secure WebSocket endpoint");
  }
  const ws = new WebSocketImpl(address);
  const incoming = [];
  const ready = new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", () => reject(new Error("Connection failed")), { once: true });
    ws.addEventListener("close", () => reject(new Error("Connection closed")), { once: true });
  });
  ws.addEventListener("message", (event) => {
    if (typeof event.data !== "string" || event.data.length > 32768 || incoming.length >= 32)
      return;
    try {
      incoming.push(JSON.parse(event.data));
    } catch {
      /* Ignore non-JSON messages. */
    }
  });
  return {
    async send(value) {
      const payload = JSON.stringify(value);
      if (!payload || payload.length > 32768) throw new Error("Invalid WebSocket payload");
      await ready;
      if (ws.readyState !== 1 || ws.bufferedAmount > 65536)
        throw new Error("WebSocket unavailable");
      ws.send(payload);
    },
    drain() {
      return incoming.splice(0);
    },
    close() {
      ws.close();
    },
  };
}

export function discordWebhook(reply, endpoint, content) {
  if (!content || content.length > 2000) throw new Error("Invalid Discord message length");
  reply.http("discord", endpoint, { content, allowed_mentions: { parse: [] } });
}
