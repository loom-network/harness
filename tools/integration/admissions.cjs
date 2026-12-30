const assert = require('node:assert/strict');
const { once } = require('node:events');
const { randomUUID } = require('node:crypto');
const { readFileSync } = require('node:fs');
const mc = require('../../../loom/tools/stress/build/node_modules/minecraft-protocol');
const { options, delay } = require('./client.cjs');

const credentials = readFileSync('build/fixture.toml', 'utf8').split('[servers.hub]')[1];
const secret = credentials.match(/secret = "([^"]+)"/)[1];
const port = 25601;

async function post(path, data, key = secret) {
  const response = await fetch('http://127.0.0.1:25611/' + path, {
    method: 'POST',
    headers: { Authorization: 'Bearer ' + key },
    body: JSON.stringify(data),
    signal: AbortSignal.timeout(5000),
  });
  if (!response.ok) return response.status;
  return response.json();
}

function login(name, ticket) {
  return mc.createClient({
    ...options,
    username: name,
    port,
    auth(client, settings) {
      client.username = name;
      client.uuid = ticket;
      settings.connect(client);
    },
  });
}

async function reject(name, ticket) {
  const client = login(name, ticket);
  try {
    const [message] = await once(client, 'disconnect', { signal: AbortSignal.timeout(5000) });
    assert.match(message.reason, /admission/);
  } finally {
    client.end();
  }
}

async function run() {
  assert.equal(await post('health', null, 'invalid'), 403);
  const { boot } = await post('health', null);
  const request = {
    boot,
    ticket: randomUUID(),
    session: randomUUID(),
    generation: 1,
    player: randomUUID(),
    name: 'ProfileTest',
    region: -1,
    properties: [{ name: 'textures', value: 'fixture', signature: 'example' }],
  };
  assert.notEqual(await post('reserve', { ...request, boot: randomUUID() }), 'ok');
  assert.equal(await post('reserve', request), 'ok');
  assert.notEqual(await post('reserve', request), 'ok');
  assert.notEqual(await post('commit', request), 'ok');
  await reject('WrongName', request.ticket);
  const client = login(request.name, request.ticket);
  try {
    const [profile] = await once(client, 'success', { signal: AbortSignal.timeout(5000) });
    assert.equal(profile.uuid, request.player);
    assert.deepEqual(profile.properties, request.properties);
    await reject(request.name, request.ticket);
    assert.notEqual(await post('commit', { ...request, generation: 2 }), 'ok');
    assert.equal(await post('commit', request), 'ok');
    assert.equal(await post('cancel', request), 'ok');
    assert.equal(await post('cancel', request), 'ok');
  } finally {
    client.end();
  }
  await reject(request.name, request.ticket);
  assert.equal((await post('health', null)).reserved, 0);
  const expiring = { ...request, ticket: randomUUID(), generation: 2 };
  assert.equal(await post('reserve', expiring), 'ok');
  await delay(25500);
  await reject(request.name, expiring.ticket);
  assert.equal((await post('health', null)).reserved, 0);
  console.log('Admission checks passed');
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
