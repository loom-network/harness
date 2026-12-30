const fs = require('node:fs');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const assert = require('node:assert/strict');
const { connect, command, waitFor, delay } = require('./client.cjs');

async function run() {
  const config = fs
    .readFileSync('build/fixture.toml', 'utf8')
    .replace('25600', '25603')
    .replace('[servers.survival]', '[servers.survival]\nrequired_channels = ["example:access"]');
  fs.writeFileSync('build/compatibility.toml', config);
  const process = spawn('target/debug/harness.exe', ['build/compatibility.toml']);
  let client;
  try {
    await once(process.stderr, 'data', { signal: AbortSignal.timeout(10000) });
    await delay(1000);
    client = connect('Compatibility', 'hub.test', 25603);
    await waitFor(client, 'Connected to hub');
    await command(client, 'server survival', 'requires the mod channel example:access');
    client.writeChannel('minecraft:register', ['example:access']);
    await command(client, 'server survival', 'Connected to survival');
    await command(client, 'hub', 'Connected to hub');
    client.writeChannel('minecraft:unregister', ['example:access']);
    await command(client, 'server survival', 'requires the mod channel example:access');
    await command(client, 'server', 'Available:');
    client.end();
    client = connect('MissingMod', 'survival.test', 25603);
    const [packet] = await once(client, 'disconnect', { signal: AbortSignal.timeout(10000) });
    assert.match(packet.reason.value, /example:access/);
    console.log('Channel negotiation checks passed');
  } finally {
    client?.end();
    process.kill();
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
