const { releases, schema } = require("./protocol-data.cjs");
const { packetRules } = require("./packet-rules.cjs");
const { registryChanges } = require("./registry-rules.cjs");

const phases = ["login", "configuration", "play"];
const edges = releases.slice(1).map((newer, index) => {
  const older = releases[index];
  const origin = schema(older);
  const destination = schema(newer);
  const edge = { backend: older.protocol, client: newer.protocol, releases: newer.versions.join(", ") };
  if (!origin || !destination) {
    return { ...edge, schema: "missing" };
  }
  const rules = phases.flatMap(phase => [
    ...packetRules(phase, "toClient", origin, destination),
    ...packetRules(phase, "toServer", destination, origin),
  ]);
  const changes = rules.filter(({ encoding }) => encoding === "Rewrite").length;
  const unmapped = rules.filter(({ encoding }) => encoding === "Unmapped").length;
  return { ...edge, schema: "available", changes, unmapped,
    registryChanges: registryChanges(origin, destination) };
});
console.table(edges);
