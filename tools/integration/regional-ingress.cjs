const edge = require("../deploy/regional/edge.cjs");

const host = "127.0.0.1";

function reachable(port) {
  return edge.probe({ host, port });
}

function listen(port, sites) {
  const gateways = sites.map(site => ({ gateway: { host, port: site.gateway } }));
  return edge.listen({ host, port }, gateways);
}

module.exports = { listen, reachable };
