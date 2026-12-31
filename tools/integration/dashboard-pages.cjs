const assert = require("node:assert/strict");
const { command } = require("./client.cjs");

async function verify(call, client, username) {
  const pages = await call("pages");
  assert.equal(pages.length, 2);
  for (const page of pages) {
    const table = await call("pages/" + page.addon + "/" + page.id);
    assert.ok(table.columns.length > 0);
  }
  assert.deepEqual(await call("views"), [
    { addon: "economy", id: "transactions", title: "Transactions", kind: "react" },
  ]);
  await command(client, "reward", "100");
  const ledger = await call("views/economy/transactions");
  assert.ok(ledger.transactions.some((entry) => entry.recipient === username && entry.amount === 100));
  await call("views/economy/unknown", undefined, 404);
  const addons = await call("addons");
  const economy = addons.find((addon) => addon.name === "economy");
  assert.ok(economy.dependencies.includes("dashboard"));
  assert.ok(economy.provides.includes("economy.ledger"));
  return economy;
}

module.exports = { verify };
