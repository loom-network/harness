const assert = require('node:assert/strict');
const { spawn, execFileSync } = require('node:child_process');
const { once } = require('node:events');
const fs = require('node:fs');
const { connect, waitFor, delay, command } = require('./client.cjs');

const dir = fs.mkdtempSync('build/console-');
const path = dir + '/harness.toml';
const exe = process.env.HARNESS_TEST_EXE || 'target/debug/harness.exe';
const config = fs.readFileSync('build/fixture.toml', 'utf8').replace('25600', '25603');
const denied = config.replace('[servers.hub]', '[servers.hub]\npermission="locked"');

async function run() {
  fs.writeFileSync(path, denied);
  fs.mkdirSync(dir + '/addons');
  fs.copyFileSync('extensions/social/build/libs/harness-social-1.0.0.jar', dir + '/addons/social.jar');
  const env = { ...process.env, HARNESS_JAVA: process.env.LOOM_STRESS_JAVA };
  const proxy = spawn(exe, [path], { env, stdio: ['pipe', 'pipe', 'pipe'] });
  let output = '';
  for (const stream of [proxy.stdout, proxy.stderr]) {
    stream.on('data', data => { output += data.toString(); });
  }
  async function consoleCommand(command, expected) {
    const start = output.length;
    proxy.stdin.write(command + '\n');
    const deadline = Date.now() + 12000;
    while (!output.slice(start).includes(expected)) {
      if (Date.now() >= deadline) throw new Error('Console timeout for ' + command + '\n' + output);
      await delay(50);
    }
  }
  let client;
  try {
    await once(proxy.stderr, 'data', { signal: AbortSignal.timeout(12000) });
    await consoleCommand('help', 'reload');
    await consoleCommand('addons', 'Loaded addons: social');
    await consoleCommand('unknown', 'Unknown command');
    for (let attempt = 0; attempt < 2; attempt++) {
      client = connect('RetryUser', 'hub.test', 25603);
      const [error] = await once(client, 'disconnect', { signal: AbortSignal.timeout(8000) });
      assert.match(error.reason, /No available server/);
      client.end();
    }
    fs.writeFileSync(path, 'invalid = true');
    await consoleCommand('reload', 'Previous revision remains active');
    await consoleCommand('status', 'Revision 1');
    fs.writeFileSync(path, config);
    await consoleCommand('/reload', 'Revision 2');
    client = connect('RetryUser', 'hub.test', 25603);
    await waitFor(client, 'Connected to hub');
    await consoleCommand('list', 'RetryUser');
    await consoleCommand('history RetryUser', 'No eligible server available');
    // Only interrupt the managed JVM belonging to this disposable test proxy.
    const host = Number(execFileSync('powershell.exe', [
      '-NoProfile', '-Command',
      'Get-CimInstance Win32_Process -Filter "ParentProcessId=' + proxy.pid + '" | ' +
      'Where-Object { $_.Name -eq "java.exe" -and $_.CommandLine -like "*harness-host.jar*" } | ' +
      'Select-Object -ExpandProperty ProcessId',
    ], {encoding: 'utf8'}).trim());
    assert.ok(Number.isSafeInteger(host) && host > 0);
    process.kill(host);
    await delay(2700);
    assert.match(output, /Restarted Java host/);
    await command(client, 'players', 'RetryUser (hub)');
    const kicked = once(client, 'kick_disconnect', { signal: AbortSignal.timeout(10000) });
    fs.writeFileSync('build/fixture.command', 'console hub kick RetryUser Test');
    await kicked;
    client.end();
    client = connect('RetryUser', 'hub.test', 25603);
    await waitFor(client, 'Connected to hub');
    const stopped = once(proxy, 'exit', { signal: AbortSignal.timeout(10000) });
    proxy.stdin.write('stop\n');
    assert.equal((await stopped)[0], 0);
    console.log('Console, rejected login, kick and immediate reconnect checks passed');
  } finally {
    client?.end();
    if (proxy.exitCode === null) proxy.kill();
  }
}
run().catch(error => { console.error(error); process.exitCode = 1; });
