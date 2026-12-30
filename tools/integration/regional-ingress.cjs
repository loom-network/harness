const net = require("node:net");
const { once } = require("node:events");
const minecraft = require("../../../loom/tools/stress/build/node_modules/minecraft-protocol");

const host = "127.0.0.1";

async function reachable(port) {
  const status = await minecraft.ping({
    host, port, version: "1.21.1", closeTimeout: 1600, noPongTimeout: 350,
  }).catch(() => null);
  return status?.version?.protocol === 767;
}

async function listen(port, sites) {
  const sockets = new Set();
  function watch(socket) {
    sockets.add(socket);
    socket.on("error", () => socket.destroy());
    socket.once("close", () => sockets.delete(socket));
  }

  async function route(client) {
    const healthy = await Promise.all(sites.map(site => reachable(site.gateway)));
    for (const [index, site] of sites.entries()) {
      if (client.destroyed) return;
      if (!healthy[index]) continue;
      const proxy = net.createConnection({ host, port: site.gateway });
      watch(proxy);
      proxy.setTimeout(1000, () => proxy.destroy(new Error("Gateway connection timed out")));
      if (!await once(proxy, "connect").then(() => true, () => false)) continue;
      proxy.setTimeout(0);
      if (client.destroyed) {
        proxy.destroy();
        return;
      }
      client.once("close", () => proxy.destroy());
      proxy.once("close", () => client.destroy());
      client.pipe(proxy).pipe(client);
      return;
    }
    client.destroy();
  }

  const listener = net.createServer(client => {
    watch(client);
    route(client).catch(() => client.destroy());
  });
  listener.listen(port, host);
  await once(listener, "listening");
  return () => {
    for (const socket of sockets) socket.destroy();
    listener.close();
  };
}

module.exports = { listen, reachable };
