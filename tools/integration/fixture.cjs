const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { randomBytes } = require('node:crypto');

const root = path.resolve(__dirname, '../..');
const loom = path.resolve(root, '../loom');
const local = path.join(loom, 'local-server');
const work = path.join(root, 'build');
const host = '127.0.0.1';
const version = '1.21.1';
const servers = new Map();

function prepare(id, port, parallel, benchmark) {
  const dir = fs.mkdtempSync(path.join(work, id + '-'));
  const copy = (name, from = local) =>
    fs.cpSync(path.join(from, name), path.join(dir, name), { recursive: true });
  for (const file of [
    'server.jar',
    'fabric-server-launch.jar',
    'eula.txt',
    'libraries',
    '.fabric/server',
  ]) {
    copy(file);
  }
  if (!/^eula=true$/m.test(fs.readFileSync(path.join(dir, 'eula.txt'), 'utf8'))) {
    throw new Error('An accepted local EULA is required');
  }
  fs.mkdirSync(path.join(dir, 'config'));
  fs.mkdirSync(path.join(dir, 'mods'));
  copy('mods/fabric-api-0.116.7+1.21.1.jar');
  if (process.env.HARNESS_STATE_TEST === '1') {
    const stateJar='harness-player-state-1.0.0.jar';
    fs.copyFileSync(path.join(root,'extensions/player-state/build/libs',stateJar),path.join(dir,'mods',stateJar));
    fs.writeFileSync(path.join(dir,'config/harness-state.properties'),
      'group=survival\nfields=inventory,equipment,experience,position\ndirectory='+
      path.resolve(process.env.HARNESS_STATE_DIR || path.join(work,'state-fixture')).replaceAll('\\','/')+'\n');
  }
  const jar = 'loom-mc1.21.1-0.1.0.jar';
  const sourceJar = benchmark && process.env.HARNESS_BENCH_LOOM
    ? process.env.HARNESS_BENCH_LOOM
    : process.env.HARNESS_TEST_LOOM_JAR || path.join(loom, 'engine-fabric/build/libs', jar);
  fs.copyFileSync(sourceJar, path.join(dir, 'mods', jar));
  const secret = randomBytes(32).toString('hex');
  const config = [
    'server-ip=' + host,
    'server-port=' + port,
    'online-mode=false',
    'enforce-secure-profile=false',
    'level-seed=424242',
    'level-type=minecraft:flat',
    'view-distance=4',
    'simulation-distance=4',
    'generator-settings={"biome":"minecraft:plains","layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:dirt","height":2},{"block":"minecraft:grass_block","height":1}]}',
    'spawn-protection=0',
    'gamemode=creative',
    'max-players=' + (benchmark ? 72 : 8),
    'enable-rcon=false',
  ];
  if (process.env.HARNESS_PACK_TEST === '1') {
    config.push(
      'resource-pack=http://127.0.0.1:25620/' + id + '.zip',
      'require-resource-pack=' + (id === 'survival')
    );
  }
  fs.writeFileSync(path.join(dir, 'server.properties'), config.join('\n'));
  fs.writeFileSync(
    path.join(dir, 'config/loom.properties'),
    'worker-threads=2\nparallel-region-ticking=' + parallel + '\n'
  );
  if (benchmark === 'velocity') return { id, dir, port };
  fs.writeFileSync(
    path.join(dir, 'config/harness.properties'),
    'id=' +
      id +
      '\nport=' +
      (port + 10) +
      '\nsecret=' +
      secret +
      '\n' +
      (id === 'survival' && !benchmark && process.env.HARNESS_STATE_TEST!=='1' ?
        'spawn.east=4,-60,4,1\nspawn.west=-4,-60,-4,4\n' : '')
  );
  return { id, dir, port, secret };
}

function start(server) {
  const java = process.env.LOOM_STRESS_JAVA || 'java';
  const output = fs.openSync(path.join(server.dir, 'console.log'), 'a');
  const child = spawn(
    java,
    ['-Xmx1G', '-XX:ActiveProcessorCount=4', '-jar', server.launcher ?? 'fabric-server-launch.jar', 'nogui'],
    { cwd: server.dir, stdio: ['pipe', output, output] }
  );
  fs.closeSync(output);
  server.child = child;
  child.on('exit', (code) => console.log(server.id, 'exited', code));
  console.log(server.id, server.dir);
}

function configure() {
  fs.mkdirSync(work, { recursive: true });
  const config = [
    'listen = "127.0.0.1:25600"',
    'offline_fixture = true',
    'lobby = "hub"',
    'maintenance = "hub"',
    '[hosts]',
    '"survival.test" = "survival"',
    '"network.test" = "network"',
    '[modes]',
    'survival = "survival"',
    '[groups]',
    'network = ["hub", "survival"]',
  ];
  for (const [id, port] of [
    ['hub', 25601],
    ['survival', 25602],
  ]) {
    const server = prepare(id, port, id === 'survival');
    servers.set(id, server);
    config.push(
      '[servers.' + id + ']',
      'address = "' + host + ':' + port + '"',
      'control = "' + host + ':' + (port + 10) + '"',
      'secret = "' + server.secret + '"'
    );
    if (id === 'survival') {
      config.push('fallback = ["hub"]');
      if(process.env.HARNESS_STATE_TEST!=='1') config.push('placement = true');
    }
  }
  fs.writeFileSync(path.join(work, 'fixture.toml'), config.join('\n'));
}

async function stop(server) {
  if (server.child.exitCode !== null || server.child.signalCode !== null) return;
  const closed = once(server.child, 'exit');
  server.child.stdin.write('stop\n');
  const timer = setTimeout(() => server.child.kill(), 45000);
  await closed;
  clearTimeout(timer);
}

async function main() {
  configure();
  for (const server of servers.values()) start(server);
  const input = path.join(work, 'fixture.command');
  while (true) {
    await new Promise((resolve) => setTimeout(resolve, 100));
    if (!fs.existsSync(input)) continue;
    const line = fs.readFileSync(input, 'utf8');
    fs.unlinkSync(input);
    const [command, id] = line.trim().split(' ');
    if (command === 'quit') break;
    const server = servers.get(id);
    if (!server) continue;
    if (command === 'stop') await stop(server);
    if (command === 'crash') server.child.kill();
    if (command === 'start' && (server.child.exitCode !== null || server.child.signalCode !== null))
      start(server);
    if (command === 'console') server.child.stdin.write(line.trim().slice(9 + id.length) + '\n');
  }
  await Promise.all([...servers.values()].map(stop));
}

module.exports = { prepare, start, stop };
if (require.main === module) main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
