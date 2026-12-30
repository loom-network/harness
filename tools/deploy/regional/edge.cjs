const net = require("node:net");
const { once } = require("node:events");

function varInt(value) {
  const bytes = [];
  while (value >= 128) {
    bytes.push((value & 127) | 128);
    value >>>= 7;
  }
  bytes.push(value);
  return Buffer.from(bytes);
}

function readInt(buffer, start) {
  let value = 0;
  for (let index = start; index < Math.min(buffer.length, start + 5); index++) {
    const byte = buffer[index];
    value |= (byte & 127) << (7 * (index - start));
    if (byte < 128) return { value, end: index + 1 };
  }
}

function probe(gateway) {
  return new Promise(resolve => {
    const socket = net.createConnection(gateway.port, gateway.host);
    let incoming = Buffer.alloc(0);
    function finish(ready) {
      resolve(ready);
      socket.destroy();
    }
    socket.setTimeout(1400, () => finish(false));
    socket.once("error", () => finish(false));
    socket.once("close", () => finish(false));
    socket.once("connect", () => {
      const host = Buffer.from(gateway.host);
      const handshake = Buffer.concat([Buffer.from([0]), varInt(767), varInt(host.length), host,
        Buffer.from([gateway.port >> 8, gateway.port & 255, 1])]);
      socket.write(Buffer.concat([varInt(handshake.length), handshake, Buffer.from([1, 0])]));
    });
    socket.on("data", chunk => {
      if (incoming.length + chunk.length > 65536) return finish(false);
      incoming = Buffer.concat([incoming, chunk]);
      const frame = readInt(incoming, 0);
      if (!frame || incoming.length < frame.end + frame.value) return;
      const packet = readInt(incoming, frame.end);
      if (packet?.value !== 0) return finish(false);
      const size = readInt(incoming, packet.end);
      if (!size || size.end + size.value !== frame.end + frame.value) return finish(false);
      try {
        const status = JSON.parse(incoming.toString("utf8", size.end, size.end + size.value));
        return finish(status?.version?.protocol === 767);
      } catch {
        return finish(false);
      }
    });
  });
}

async function listen(entry, sites) {
  const sockets = new Set();
  function watch(socket) {
    sockets.add(socket);
    socket.on("error", () => socket.destroy());
    socket.once("close", () => sockets.delete(socket));
  }
  async function relay(client) {
    const ready = await Promise.all(sites.map(site => probe(site.gateway)));
    for (const [index, site] of sites.entries()) {
      if (client.destroyed) return;
      if (!ready[index]) continue;
      const upstream = net.createConnection(site.gateway.port, site.gateway.host);
      watch(upstream);
      upstream.setTimeout(1400, () => upstream.destroy(new Error("Gateway connect timeout")));
      if (!await once(upstream, "connect").then(() => true, () => false)) continue;
      upstream.setTimeout(0);
      if (client.destroyed) return upstream.destroy();
      client.once("close", () => upstream.destroy());
      upstream.once("close", () => client.destroy());
      client.pipe(upstream).pipe(client);
      return;
    }
    client.destroy();
  }
  const server = net.createServer(client => {
    watch(client);
    relay(client).catch(() => client.destroy());
  });
  server.listen(entry.port, entry.host);
  await once(server, "listening");
  return () => {
    for (const socket of sockets) socket.destroy();
    server.close();
  };
}

module.exports = { listen, probe };
