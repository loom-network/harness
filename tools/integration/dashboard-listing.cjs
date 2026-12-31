const assert = require("node:assert/strict");
const minecraft = require("../../../loom/tools/stress/build/node_modules/minecraft-protocol");

function ping() {
  return new Promise((resolve, reject) => minecraft.ping({
    host: "127.0.0.1", port: 25655, version: "1.21.1",
  }, (error, status) => error ? reject(error) : resolve(status)));
}

async function verify(call) {
  const previous = await call("server-list");
  const settings = {
    motd: [{ left: "<red>Welcome</red>", center: "{online}/{max}", right: "{route}" }, { center: "{version}" }],
    playerList: [{ left: "<gold>Live</gold>", right: "{total_players}" }], online: 17, max: 37,
  };
  const preview = await call("server-list/preview", { revision: previous.revision, settings });
  assert.equal(preview.online, 17);
  assert.equal(preview.max, 37);
  assert.ok(preview.motd[0].some((span) => span.text === "Welcome" && span.color === "red" && span.pixels > 0));
  assert.ok(preview.sample[0].some((span) => span.text === "Live" && span.color === "#ffaa00"));
  assert.deepEqual(await call("server-list"), previous);
  const updated = await call("server-list", { revision: previous.revision, settings });
  try {
    await call("server-list", { revision: previous.revision, settings }, 409);
    await call("server-list", { revision: updated.revision, settings: { ...settings, motd: [{}, {}, {}] } }, 400);
    const status = await ping();
    assert.equal(status.players.online, 17);
    assert.equal(status.players.max, 37);
    assert.ok(status.players.sample[0].name.includes("§6Live"));
    assert.ok(status.description.extra.some((part) => part.text === "Welcome" && part.color === "red"));
    assert.ok(status.description.extra.some((part) => part.text === "17/37"));
    assert.ok(status.description.extra.some((part) => part.text === "entry"));
    assert.equal(status.description.extra.filter((part) => part.text === "\n").length, 1);
    console.log("Minecraft status applied rich MOTD columns and custom hover rows, variables and counts.");
  } finally {
    await call("server-list", { revision: updated.revision, settings: previous.settings });
  }
}

module.exports = { verify };
