const fs = require('node:fs');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { connect, delay, command, waitFor } = require('./client.cjs');

async function run() {
  const dir = fs.mkdtempSync('build/queue-');
  const path = dir + '/harness.toml';
  fs.writeFileSync(path, fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603'));
  fs.cpSync('extensions/matchmaking',dir + '/addons/matchmaking',{recursive:true});
  const proxy = spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let first, second;
  try {
    await delay(1500);
    first = connect('QueueA','hub.test',25603);
    await waitFor(first,'Connected to hub');
    second = connect('QueueB','hub.test',25603);
    await waitFor(second,'Connected to hub');
    const ready = new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error('Missing ready check')), 8000);
      first.on('system_chat',packet => {
        if (JSON.stringify(packet.content).includes('/queue ready')) {
          clearTimeout(timeout);
          resolve();
        }
      });
    });
    await command(first,'queue join survival 2','Queue position #1');
    await command(second,'queue join survival 2','Queue position #2');
    await command(second,'queue leave','Left the queue.');
    await command(second,'queue ready','There is no active ready check.');
    await ready;
    const switched = waitFor(first,'Connected to survival');
    await command(first,'queue ready','Ready for survival.');
    await switched;
    await command(first,'queue','You are not in a queue.');
    const next=waitFor(second,'about ');
    second.write('chat_command',{command:'queue join survival'});
    await next;
    await command(second,'queue leave','Left the queue.');
    assert.equal(first.ended,false);
    console.log('Queue position, cancellation, ready check, transfer and ETA passed');
  } finally {
    first?.end();
    second?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
