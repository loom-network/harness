const assert = require("node:assert/strict");

async function beforeRestart(call) {
  const stats = await call("statistics/1h");
  assert.ok(stats.peak >= 1);
  assert.ok(stats.totals.login.success >= 1);
  assert.ok(stats.totals.transfer.failure >= 1);
  assert.ok(stats.totals.addonTimeouts >= 1);
  return stats;
}

async function afterRestart(call, stats) {
  const saved = await call("statistics/24h");
  assert.ok(saved.peak >= stats.peak);
  assert.ok(saved.totals.login.success >= stats.totals.login.success);
  assert.ok(saved.failures.some((row) => row.protocol === 767));
}

module.exports = { beforeRestart, afterRestart };
