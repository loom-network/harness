const assert = require("node:assert/strict");
const { DatabaseSync } = require("node:sqlite");

function snapshot(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    const rows = db.prepare("SELECT namespace,record_key,payload FROM harness_records").all();
    return new Map(
      rows.map((row) => [row.namespace + "/" + row.record_key, JSON.parse(row.payload)]),
    );
  } finally {
    db.close();
  }
}

function verify(source, target, namespace = "harness") {
  const before = snapshot(source);
  const after = snapshot(target);
  const get = (owner, key) => after.get(namespace + "/" + owner + "/document/" + key);
  const checked = new Set();
  for (const [key, record] of before) {
    const [prefix, owner, ...parts] = key.split("/");
    if (prefix !== namespace || ["document", "index"].includes(parts[0])) {
      assert.deepEqual(after.get(key), record);
      checked.add(owner);
      continue;
    }
    const [scope, player, prop] = parts;
    const { value, expires } = record;
    if (owner === "social" && scope === "@state") {
      for (const [table, entries] of Object.entries(value)) {
        for (const [id, old] of Object.entries(entries)) {
          const current = get(owner, table + "/" + id).value;
          assert.equal(current.id, id);
          if (table === "players") {
            const { party, ...profile } = old;
            assert.deepEqual(current.value, profile);
            assert.equal(current.partyId, party);
            assert.equal(current.party, undefined);
            if (party) assert.ok(get(owner, "parties/" + party).value.value.includes(id));
          } else {
            if (table === "online" && old.notices) {
              old.notices = old.notices.map((n) =>
                typeof n === "string" ? { key: "notice.legacy", player: n } : n,
              );
            }
            assert.deepEqual(current.value, old);
          }
        }
      }
    } else if (owner === "quests") {
      assert.deepEqual(get(owner, "progress/" + player).value[prop], value);
    } else if (owner === "ranks") {
      const rank = get(owner, "assignments/" + player.slice(5));
      assert.equal(rank.value.rankId, value);
      assert.equal(rank.expires, expires);
      assert.equal(get(owner, "ranks/" + value).value.id, value);
    } else if (owner === "waypoints") {
      const name = (prop ?? player).slice(9);
      const id = (scope === "network" ? "network" : player) + "." + name;
      const record = get(owner, "places/" + id);
      assert.equal(record.expires, expires);
      for (const [field, item] of Object.entries(value))
        assert.deepEqual(record.value[field], item);
      assert.ok(
        [...after.keys()].some((k) => k.includes("/index/places/owner/") && k.endsWith("/" + id)),
      );
    } else if (owner === "economy") {
      const [name, id] = player.split(".");
      if (scope === "player") {
        if (prop === "reward") {
          const reward = get(owner, "rewards/" + player);
          assert.equal(reward.value.next, value);
          assert.equal(reward.expires, expires);
        } else {
          const inv = get(owner, "inventories/" + player).value;
          if (prop === "equipped") assert.equal(inv.equipped, value);
          else assert.ok(inv.owned.includes(prop.slice(6)));
        }
        assert.ok(get(owner, "accounts/" + player));
      } else if (name === "balance") {
        const account = get(owner, "accounts/" + id);
        assert.equal(account.value.balance, value);
        assert.equal(account.expires, expires);
      } else if (name === "mail") {
        const mail = get(owner, "mailboxes/" + id);
        assert.deepEqual(mail.value.letters, value);
        assert.equal(mail.expires, expires);
      } else {
        const lot = get(owner, "lots/" + id).value;
        const { seller, bidder, ...fields } = value;
        assert.deepEqual(lot, {
          id,
          ...fields,
          sellerId: seller,
          ...(bidder ? { bidderId: bidder } : {}),
        });
        assert.ok(get(owner, "accounts/" + seller));
        if (bidder) assert.ok(get(owner, "accounts/" + bidder));
      }
    } else {
      assert.deepEqual(after.get(key), record);
    }
    checked.add(owner);
  }
  console.log("Verified " + before.size + " source rows across " + [...checked].join(", "));
}

if (require.main === module) verify(...process.argv.slice(2));
module.exports = { verify };
