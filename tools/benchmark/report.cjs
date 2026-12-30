const fs = require('node:fs');
const assert = require('node:assert/strict');

function read(path) {
  return JSON.parse(fs.readFileSync(path, 'utf8'));
}

function percentile(values, fraction) {
  const sorted = values.slice().sort((a, b) => a - b);
  return Math.round(sorted[Math.ceil(sorted.length * fraction) - 1]);
}

function latencies(values) {
  return [0.5, 0.95, 0.99].map(p => percentile(values, p)).join(' / ');
}

function summarize(run, count, label) {
  const trials = run.rows.filter(row => row.count === count && row.tag !== 'pressure');
  if (!trials.length) return '';
  const values = key => trials.flatMap(row => row[key]);
  const countFailures = key => values(key).reduce((sum, value) => sum + value, 0);
  const tick = [0, 1].map(i => percentile(trials.flatMap(row => row.ticks[i].map(t => t.p95)), 0.95));
  const cpu = trials.reduce((total, row) => total + row.cpuPercent * row.seconds, 0) /
      trials.reduce((total, row) => total + row.seconds, 0);
  return '| ' + [
    label, count, trials.length, latencies(values('logins')), latencies(values('switches')),
    ['failedLogins', 'failedSwitches', 'disconnects'].map(countFailures).join(' / '),
    tick.join(' / '), cpu.toFixed(1), Math.round(Math.max(...values('peakMiB'))),
  ].join(' | ') + ' |';
}

const [baseline, tuned, velocity] = process.argv.slice(2).map(read);
assert.equal(baseline.meta.loomSha256, tuned.meta.loomSha256);
assert.equal(tuned.meta.loomSha256, velocity.meta.loomSha256);
const lines = [
  '# Harness and Velocity measurements',
  '',
  'Local Minecraft Java 1.21.1 fixtures on Windows 11, Core i5-14400F, 16 GB RAM, Java 21 and Node ' +
      tuned.meta.node + '. Two fresh flat worlds used seed 424242, view and simulation distance 4, ' +
      'two Loom workers and 1 GiB JVM heaps. Hub used serial ticking and survival used parallel ticking.',
  '',
  'Both proxies ran on loopback with offline identities. Harness used the Loom admission bridge. ' +
      'Velocity 3.5.1 build 615 used forwarding mode none, a 512 MiB heap and four active processors. ' +
      'The client and servers shared the host. These results describe short bursts on these builds.',
  '',
  'After four warm-up clients each trial logged in batches of up to 24 at 10.1 second intervals. ' +
      'Clients switched to survival and back. One client paused reading for 400 ms on each switch.',
  '',
  'Times are nearest-rank median / p95 / p99 in milliseconds from connection or command to the ' +
      'first position packet. Only successful samples contribute to latency. Failures count login ' +
      'timeouts / failed switches / unexpected disconnects. Tick figures are the p95 of sampled ' +
      'rolling world-loop p95 values for hub / survival. CPU is proxy usage as a percentage of one ' +
      'logical processor. RSS is peak sampled proxy working set in MiB.',
  '',
  '| Proxy | Clients | Trials | Login ms | Switch ms | Failures | Tick ms | CPU % | RSS MiB |',
  '| --- | ---: | ---: | --- | --- | --- | --- | ---: | ---: |',
];
for (const count of [4, 12, 32, 40]) {
  lines.push(summarize(velocity, count, 'Velocity'));
  lines.push(summarize(baseline, count, 'Harness initial'));
  if (count >= 32) lines.push(summarize(tuned, count, 'Harness tuned'));
}
lines.push('', '## Build identities', '',
  '- Loom SHA-256 `' + tuned.meta.loomSha256 + '`',
  '- Velocity SHA-256 `' + velocity.meta.proxySha256 + '`',
  '- Initial Harness SHA-256 `' + baseline.meta.proxySha256 + '`',
  '- Tuned Harness SHA-256 `' + tuned.meta.proxySha256 + '`',
  '', 'Generate the table with `node tools/benchmark/report.cjs initial.json tuned.json velocity.json`.',
);
console.log(lines.join('\n'));
