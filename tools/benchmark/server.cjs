const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { createHash } = require('node:crypto');
const { prepare, start, stop } = require('../integration/fixture.cjs');
const { delay } = require('../integration/client.cjs');

const root = path.resolve(__dirname, '../..');
const build = path.join(root, 'build');
const velocity = path.join(build, 'velocity-3.5.1-615.jar');
const checksum = 'b4e3164df5377346854dc6cb9e6a78022b1946ff69e89676313f5f6f1c6f0fb3';

function digest(file) {
  return createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

function launch(dir, mode, servers) {
  const [hub, survival] = servers;
  const exe = process.env.HARNESS_BENCH_PROXY || path.join(root, 'target/release/harness.exe');
  const config = mode === 'velocity'
    ? [
      'config-version = "2.8"', 'bind = "127.0.0.1:25600"', 'online-mode = false',
      'force-key-authentication = false', 'player-info-forwarding-mode = "none"',
      '[servers]', 'hub = "127.0.0.1:25601"', 'survival = "127.0.0.1:25602"', 'try = ["hub"]',
      '[forced-hosts]', '"hub.test" = ["hub"]',
      '[advanced]', 'login-ratelimit = 0', 'compression-threshold = 256',
    ]
    : [
      'listen = "127.0.0.1:25600"', 'offline_fixture = true', 'lobby = "hub"',
      '[hosts]', '"network.test" = "network"', '[groups]', 'network = ["hub","survival"]',
      ...[hub, survival].flatMap(({id, port, secret}) => [
        '[servers.' + id + ']', 'address = "127.0.0.1:' + port + '"',
        'control = "127.0.0.1:' + (port + 10) + '"', 'secret = "' + secret + '"',
      ]),
    ];
  const file = mode + '.toml';
  fs.writeFileSync(path.join(dir, file), config.join('\n'));
  const log = fs.openSync(path.join(dir, 'proxy.log'), 'a');
  const command = mode === 'velocity' ? process.env.LOOM_STRESS_JAVA : exe;
  const args = mode === 'velocity'
    ? ['-Xmx512M', '-XX:ActiveProcessorCount=4', '-jar', velocity] : [file];
  const child = spawn(command, args, {cwd:dir, stdio:['pipe',log,log]});
  fs.closeSync(log);
  return child;
}

async function ready(child, file, pattern, offset = 0) {
  const limit = Date.now() + 150000;
  while (Date.now() < limit) {
    if (child.exitCode !== null || child.signalCode !== null) throw Error('Exited: ' + file);
    if (fs.existsSync(file) && pattern.test(fs.readFileSync(file,'utf8').slice(offset))) return;
    await delay(250);
  }
  throw Error('Startup timeout: ' + file);
}

async function boot(server) {
  const file = path.join(server.dir, 'console.log');
  const offset = fs.existsSync(file) ? fs.readFileSync(file,'utf8').length : 0;
  start(server);
  await ready(server.child,file,/Done \(/,offset);
}

async function run(mode, workload) {
  if (!['velocity','harness'].includes(mode)) throw Error('Choose velocity or harness');
  if (mode === 'velocity' && digest(velocity) !== checksum) throw Error('Velocity checksum mismatch');
  if (!process.env.LOOM_STRESS_JAVA) throw Error('Set LOOM_STRESS_JAVA to a Java 21 executable');
  fs.mkdirSync(build,{recursive:true});
  const dir=fs.mkdtempSync(path.join(build,mode+'-bench-'));
  const servers=[prepare('hub',25601,false,mode),prepare('survival',25602,true,mode)];
  const jar=path.join(servers[0].dir,'mods/loom-mc1.21.1-0.1.0.jar');
  let proxy;
  try {
    await Promise.all(servers.map(boot));
    proxy=launch(dir,mode,servers);
    await ready(proxy,path.join(dir,'proxy.log'),mode==='velocity'?/Done \(/:/Harness listening/);
    await delay(1500);
    const binary=mode==='velocity'?velocity:(process.env.HARNESS_BENCH_PROXY||path.join(root,'target/release/harness.exe'));
    const meta={mode,proxySha256:digest(binary),loomSha256:digest(jar),node:process.version,
      mc:'1.21.1',timestamp:new Date().toISOString()};
    console.log('Ready',mode,dir);
    await workload({dir,servers,proxy,meta,mode});
  } finally {
    if (proxy && proxy.exitCode===null && proxy.signalCode===null) {
      const closed=once(proxy,'exit');
      if(mode==='velocity') proxy.stdin.write('shutdown\n');
      else proxy.kill();
      const timer=setTimeout(()=>proxy.kill(),10000);
      await closed;
      clearTimeout(timer);
    }
    await Promise.all(servers.filter(s=>s.child).map(stop));
  }
}

module.exports={run,boot};
