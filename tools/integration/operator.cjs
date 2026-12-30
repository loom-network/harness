const fs = require("node:fs");
const { delay } = require("./client.cjs");

async function operator(client, server, enabled, root = "gamemode") {
  const action = enabled ? "op" : "deop";
  const command = "console " + server + " " + action + " " + client.username;
  let changed = false;
  function tree(packet) {
    const names = packet.nodes[packet.rootIndex].children.map(
      (id) => packet.nodes[id].extraNodeData.name,
    );
    if (names.includes(root) === enabled) changed = true;
  }
  client.on("declare_commands", tree);
  try {
    fs.writeFileSync("build/fixture.command", command, { flag: "wx" });
    const deadline = Date.now() + 8000;
    while (!changed) {
      if (Date.now() > deadline) throw new Error("Missing command tree after " + command);
      await delay(50);
    }
  } finally {
    client.off("declare_commands", tree);
  }
}

module.exports = { operator };
