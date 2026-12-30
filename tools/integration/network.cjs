const { connect, waitFor, command, delay } = require('./client.cjs');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { once } = require('node:events');

function admin(action, id) {
  const result = execFileSync('target/debug/harness.exe', ['build/fixture.toml', action, id], {
    encoding: 'utf8',
    stdio: 'pipe',
  });
  return JSON.parse(result.split('Ready to stop:')[0]);
}

function fixture(command) {
  fs.writeFileSync('build/fixture.command', command);
}

async function poll(check, message, timeout = 15000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (await check()) return;
    await delay(250);
  }
  throw new Error(message);
}

async function reject(username, port) {
  const client = connect(username, 'hub.test', port);
  try {
    const [packet] = await once(client, 'disconnect', { signal: AbortSignal.timeout(10000) });
    assert.ok(packet.reason);
  } finally {
    client.end();
  }
}

async function group() {
  const players = ['One', 'Two', 'Three', 'Four'].map((name) => connect(name, 'survival.test'));
  try {
    await Promise.all(players.map((client) => waitFor(client, 'Connected to survival')));
    const result = admin('status', 'survival');
    assert.equal(result.players, 4);
    assert.equal(result.reserved, 0);
    assert.equal(result.spawns[0].occupied, 1);
    assert.equal(result.spawns[1].occupied, 3);
    assert.equal(new Set(result.online).size, 4);
    await reject('One', 25600);
    players[0].socket.pause();
    await command(players[1], 'hub', 'Connected to hub');
    await command(players[2], 'server', 'Available:');
    players[0].socket.resume();
    await delay(500);
    assert.equal(admin('status', 'hub').players, 1);
  } finally {
    for (const client of players) client.end();
  }
  await poll(() => admin('status', 'survival').players === 0, 'Sessions leaked');
}

async function maintenance() {
  const client = connect('Maintenance', 'survival.test');
  try {
    await waitFor(client, 'Connected to survival');
    const move = waitFor(client, 'Connected to hub');
    const before = admin('drain', 'survival');
    assert.ok(before.draining);
    await move;
    const after = admin('status', 'survival');
    assert.equal(after.players + after.reserved, 0);
    await command(client, 'server survival', 'No eligible');
    const fallback = connect('Fallback', 'survival.test');
    try {
      await waitFor(fallback, 'Connected to hub');
    } finally {
      fallback.end();
    }
    assert.equal(admin('reopen', 'survival').draining, false);
    await delay(1000);
    await command(client, 'server survival', 'Connected to survival');
  } finally {
    client.end();
  }
}

async function rollback() {
  const client = connect('Rollback', 'hub.test');
  try {
    await waitFor(client, 'Connected to hub');
    fixture('console survival whitelist on');
    await delay(750);
    await command(client, 'server survival', 'could not accept');
    assert.equal(admin('status', 'hub').players, 1);
    const rejected = admin('status', 'survival');
    assert.equal(rejected.players + rejected.reserved, 0);
    await command(client, 'server', 'Available:');
  } finally {
    fixture('console survival whitelist off');
    client.end();
    await delay(750);
  }
}

async function pressure() {
  const clients = [];
  try {
    fixture('console survival tick rate 5');
    await poll(() => admin('status', 'survival').tps < 8, 'Expected reduced tick rate', 30000);
    await delay(2000);
    assert.equal(admin('status', 'hub').players, 0);
    for (let index = 0; index < 4; index++) {
      clients.push(connect('Pressure' + index, 'network.test'));
    }
    await Promise.all(clients.map((client) => waitFor(client, 'Connected to hub')));
    assert.equal(admin('status', 'hub').players, 4);
    assert.equal(admin('status', 'survival').players, 0);
  } finally {
    fixture('console survival tick rate 20');
    for (const client of clients) client.end();
  }
}

async function recovery() {
  const client = connect('Recovery', 'survival.test');
  try {
    await waitFor(client, 'Connected to survival');
    const boot = admin('status', 'survival').boot;
    const moved = waitFor(client, 'Connected to hub');
    fixture('crash survival');
    await moved;
    await delay(3500);
    await command(client, 'server survival', 'No eligible');
    fixture('start survival');
    await poll(
      () => {
        try {
          const status = admin('status', 'survival');
          return status.boot !== boot && status.ready && status.spawns.some((point) => point.ready);
        } catch {
          return false;
        }
      },
      'Restart failed',
      90000
    );
    await delay(1000);
    await command(client, 'server survival', 'Connected to survival');
    await command(client, 'hub', 'Connected to hub');
  } finally {
    client.end();
  }
}

async function noFallback() {
  const client = connect('Unavailable', 'survival.test');
  try {
    await waitFor(client, 'Connected to survival');
    admin('drain', 'hub');
    await delay(1000);
    const kick = once(client, 'kick_disconnect', { signal: AbortSignal.timeout(10000) });
    fixture('crash survival');
    const [packet] = await kick;
    assert.match(packet.reason.value, /No fallback available/);
  } finally {
    client.end();
    admin('reopen', 'hub');
    fixture('start survival');
  }
}

async function run() {
  await reject('Direct', 25601);
  await group();
  await rollback();
  await maintenance();
  await recovery();
  await pressure();
  await noFallback();
  console.log('Network checks passed');
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
