const mc = require('../../../loom/tools/stress/build/node_modules/minecraft-protocol');
const assert = require('node:assert/strict');
const { once } = require('node:events');

// The fixture parser misreads 1.21.1 recipe components. Keep the raw payload
// so the test can check its length without interpreting item components.
const customPackets = {
  1.21: { play: { toClient: { types: { packet_declare_recipes: 'restBuffer' } } } },
};
const options = {
  host: '127.0.0.1',
  port: 25600,
  version: '1.21.1',
  auth: 'offline',
  customPackets,
};
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function connect(username, fakeHost, port = options.port, quiet = false, overrides = {}) {
  const client = mc.createClient({ ...options, username, fakeHost, port, ...overrides });
  client.on('error', (error) => console.error(username, error.message));
  if (!quiet) client.on('end', (reason) => console.log(username, 'closed', reason));
  client.on('disconnect', (packet) => console.log(username, 'disconnect', packet.reason));
  client.on('kick_disconnect', (packet) => console.log(username, 'kick', packet.reason));
  client.on('system_chat', (packet) => {
    if (!quiet && typeof packet.content.value === 'string') console.log(username, packet.content.value);
  });
  if (!quiet) client.on('login', (packet) => console.log(username, 'joined', packet.entityId));
  client.on('raw.declare_recipes', (packet) => {
    assert.equal(packet[0], 0x77);
    assert.ok(packet.length > 1);
  });
  client.on('ping', (packet) => client.write('pong', packet));
  client.on('add_resource_pack', (packet) => {
    const result = username === 'DeclinePack' ? 1 : 0;
    client.write('resource_pack_receive', { uuid: packet.uuid, result });
  });
  client.on('position', (packet) => {
    client.write('teleport_confirm', { teleportId: packet.teleportId });
    client.write('position', { x: packet.x, y: packet.y, z: packet.z, onGround: true });
  });
  client.on('chunk_batch_finished', () =>
    client.write('chunk_batch_received', { chunksPerTick: 10 })
  );
  return client;
}

function plain(value) {
  if (typeof value==='string') return value;
  if (!value) return '';
  if (Array.isArray(value)) return value.map(plain).join('');
  if (value.text || value.extra) return plain(value.text)+plain(value.extra);
  return plain(value.value);
}

function waitFor(client, message, milliseconds = 15000) {
  return new Promise((resolve, reject) => {
    function finish(error) {
      clearTimeout(timer);
      client.off('system_chat', receive);
      client.off('action_bar',receive);
      client.off('end', closed);
      if (error) reject(error);
      else resolve();
    }
    function receive(packet) {
      if (plain(packet.content ?? packet.text).includes(message)) finish();
    }
    function closed() {
      finish(new Error('Connection closed while waiting for ' + message));
    }
    const timer = setTimeout(() => finish(new Error('Timed out waiting for ' + message)), milliseconds);
    client.on('system_chat', receive);
    client.on('action_bar', receive);
    client.on('end', closed);
  });
}

async function command(client, text, expected) {
  const next = waitFor(client, expected);
  client.write('chat_command', { command: text });
  await next;
}

async function smoke() {
  const status = await mc.ping(options);
  assert.equal(status.version.protocol, 767);
  const client = connect('HarnessTest');
  try {
    await waitFor(client, 'Connected to hub');
    const chat = once(client, 'player_chat', { signal: AbortSignal.timeout(5000) });
    client.chat('Harness test message');
    const [message] = await chat;
    assert.equal(message.plainMessage, 'Harness test message');
    await command(client, 'server', 'Available:');
    await command(client, 'server survival', 'Connected to survival');
    await command(client, 'hub', 'Connected to hub');
    await command(client, 'mode survival', 'Connected to survival');
    await command(client, 'server missing', 'No eligible');
    await command(client, 'hub', 'Connected to hub');
    await delay(500);
  } finally {
    client.end();
  }
}

module.exports = { connect, waitFor, command, delay, options, plain };
if (require.main === module) {
  smoke().catch((error) => {
    console.error(error);
    process.exitCode = 1;
  });
}
