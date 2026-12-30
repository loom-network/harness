const http = require("node:http");
const { once } = require("node:events");
const { host, request } = require("./fixture.cjs");

async function relay(server) {
  let barrier;
  const service = http.createServer(async (req, res) => {
    try {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      const reply = await request(server, req.url, Buffer.concat(chunks));
      const data = Buffer.from(await reply.arrayBuffer());
      if (barrier?.route === req.url) {
        const waiting = barrier;
        barrier = undefined;
        waiting.resolve({ code: reply.status, text: data.toString(), close: () => res.destroy() });
        return;
      }
      res.writeHead(reply.status, {
        "Content-Type": "application/json",
        "Content-Length": data.length,
      });
      res.end(data);
    } catch {
      res.writeHead(503).end();
    }
  });
  service.listen(server.relay, host);
  await once(service, "listening");
  return {
    pause(route) {
      return new Promise((resolve) => { barrier = { route, resolve }; });
    },
    close() {
      service.closeAllConnections();
      service.close();
    },
  };
}

module.exports = { relay };
