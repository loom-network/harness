const assert = require("node:assert/strict");
const { createHash } = require("node:crypto");

function economy(rows, write) {
  const inventories = new Map();
  const accounts = new Map();
  const owners = new Set();
  for (const [key, { value, expires }] of rows) {
    const network = /^network\/(balance|mail|lot)\.(.+)$/.exec(key);
    if (network) {
      const [, type, id] = network;
      if (type === "balance") {
        accounts.set(id, { value: { id, balance: value }, expires });
      } else if (type === "mail") {
        owners.add(id);
        write("mailboxes", { accountId: id, letters: value }, expires);
      } else {
        const { seller, bidder, ...lot } = value;
        for (const player of [seller, bidder]) {
          if (player && !accounts.has(player)) {
            accounts.set(player, { value: { id: player, balance: 0 }, expires: null });
          }
        }
        write("lots", { id, ...lot, sellerId: seller, bidderId: bidder }, expires);
      }
      continue;
    }
    const [, id, name] = /^player\/([^/]+)\/(.+)$/.exec(key);
    owners.add(id);
    if (name === "reward") {
      write("rewards", { accountId: id, next: value }, expires);
      continue;
    }
    assert.equal(expires, null);
    const inventory = inventories.get(id) ?? { accountId: id, owned: [] };
    if (name === "equipped") inventory.equipped = value;
    else {
      assert.match(name, /^owned\.[a-z_]+$/);
      assert.equal(value, true);
      inventory.owned.push(name.slice(6));
    }
    inventories.set(id, inventory);
  }
  for (const id of owners) {
    if (!accounts.has(id)) accounts.set(id, { value: { id, balance: 0 }, expires: null });
  }
  for (const { value, expires } of accounts.values()) write("accounts", value, expires);
  for (const inventory of inventories.values()) write("inventories", inventory);
}

function quests(rows, write) {
  const progress = new Map();
  for (const [key, { value, expires }] of rows) {
    assert.equal(expires, null);
    const [, id, field] = /^player\/([^/]+)\/(visited|explorer)$/.exec(key);
    const record = progress.get(id) ?? { id, visited: [], explorer: false };
    record[field] = value;
    progress.set(id, record);
  }
  for (const record of progress.values()) write("progress", record);
}

function ranks(rows, write) {
  const colors = { administrator: 12, moderator: 6, supporter: 10 };
  const used = new Set();
  for (const [key, { value, expires }] of rows) {
    const [, id] = /^network\/rank\.(.+)$/.exec(key);
    assert.ok(Object.hasOwn(colors, value), "Unknown rank");
    used.add(value);
    write("assignments", { id, rankId: value }, expires);
  }
  for (const id of used) write("ranks", { id, color: colors[id] });
}

function waypoints(rows, write, index) {
  for (const [key, { value, expires }] of rows) {
    const [, player, name] = /^(?:player\/([^/]+)|network)\/waypoint\.(.+)$/.exec(key);
    const owner = player ?? "network";
    const id = owner + "." + name;
    write("places", { id, owner, name, ...value }, expires);
    const digest = createHash("sha256").update(JSON.stringify(owner)).digest("hex").slice(0, 32);
    index("index/places/owner/" + digest + "/" + id, id, expires);
  }
}

function social(rows, write) {
  assert.equal(rows.size, 1);
  const state = rows.get("@state").value;
  for (const [collection, entries] of Object.entries(state)) {
    assert.ok(["players", "parties", "online", "groups", "destinations"].includes(collection));
    for (const [id, data] of Object.entries(entries)) {
      if (collection === "players") {
        const { party, ...value } = data;
        if (party) assert.ok(state.parties[party]?.includes(id), "Missing party member");
        write(collection, { id, value, partyId: party });
      } else {
        if (collection === "online" && data.notices) {
          data.notices = data.notices.map((notice) =>
            typeof notice === "string" ? { key: "notice.legacy", player: notice } : notice,
          );
        }
        write(collection, { id, value: data });
      }
    }
  }
}

module.exports = { economy, quests, ranks, waypoints, social };
