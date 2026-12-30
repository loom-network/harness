const { connect, command, waitFor, delay } = require('./client.cjs');
const { once } = require('node:events');
const assert = require('node:assert/strict');

async function run() {
  const client = connect('CachedPack', 'hub.test');
  const packs = [];
  let resets = 0;
  client.on('add_resource_pack', (pack) => packs.push(pack));
  client.on('remove_resource_pack', () => resets++);
  try {
    await waitFor(client, 'Connected to hub');
    await command(client, 'server survival', 'Connected to survival');
    await command(client, 'hub', 'Connected to hub');
    assert.deepEqual(
      packs.map((pack) => pack.forced),
      [false, true, false]
    );
    assert.equal(packs[0].uuid, packs[2].uuid);
    assert.notEqual(packs[0].uuid, packs[1].uuid);
    assert.equal(resets, 2);
  } finally {
    client.end();
  }
  const declined = connect('DeclinePack', 'hub.test');
  try {
    await waitFor(declined, 'Connected to hub');
    const rejected = once(declined, 'disconnect', { signal: AbortSignal.timeout(10000) });
    declined.write('chat_command', { command: 'server survival' });
    const [packet] = await rejected;
    assert.ok(packet.reason);
    await delay(300);
  } finally {
    declined.end();
  }
  console.log('Resource pack checks passed');
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
