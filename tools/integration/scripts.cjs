const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { connect, command, waitFor, delay } = require('./client.cjs');

const directory = fs.mkdtempSync('build/scripts-');
const file = path.join(directory, 'harness.toml');
const addons = path.join(directory, 'addons');
const config = fs.readFileSync('build/fixture.toml', 'utf8').replace('25600', '25603');

function write(name, source) {
  const target = path.join(addons, name);
  fs.mkdirSync(path.dirname(target), {recursive: true});
  fs.writeFileSync(target, source);
}

function projects() {
  fs.writeFileSync(file, config);
  fs.cpSync('sdk/js/examples', addons, {recursive: true});
  write('welcome/index.js', 'throw new Error("src must take precedence")');
  write('welcome/src/index.js', 'throw new Error("TypeScript must take precedence")');
  write('counter/index.ts', `
    import { command, defineAddon } from "harness";
    let count: number = 0;
    command("count").argument("amount", "integer", {min: 1, max: 5})
      .executes(async (event, feedback) => {
        count += Number(event.arguments.amount);
        feedback.state(count);
        feedback.notice("Count " + count);
        return count;
      });
    export default defineAddon({capabilities: ["storage"]});
  `);
  write('package/src/index.js', `
    import { command } from "harness";
    import { label } from "@local/label";
    command("package").executes((event, reply) => {
      reply.notice(label(event.name));
      return 1;
    });
  `);
  write('package/node_modules/@local/label/package.json', JSON.stringify({
    name: '@local/label', exports: {'.': './index.cjs'},
  }));
  write('package/node_modules/@local/label/index.cjs', `
    const { basename } = require("node:path");
    exports.label = name => basename("/users/" + name) + " via npm";
  `);
  write('builtins/index.ts', `
    import { command } from "harness";
    import { basename } from "node:path";
    import { title } from "./title";
    command("builtin").executes((event, reply) => {
      reply.notice(title(basename("/players/" + event.name)));
      return 1;
    });
  `);
  write('builtins/title.ts', 'export const title = (name: string) => "Node user " + name;');
  write('commonjs/package.json', JSON.stringify({type: 'commonjs'}));
  write('commonjs/index.js', `
    const { command } = require('harness');
    command('common').executes((event, feedback) => {
      feedback.notice('CommonJS ' + event.name);
      return 1;
    });
  `);
  write('limits/index.js', `
    import { command } from 'harness';
    command('slow').executes(() => { while (true) {} });
    command('recover').executes((event, feedback) => {
      feedback.notice('Isolate recovered');
      return 1;
    });
  `);
  write('data/index.ts', 'throw new Error("data is reserved")');
}

async function run() {
  projects();
  const exe = process.env.HARNESS_TEST_EXE || 'target/debug/harness.exe';
  const proxy = spawn(exe, [file], {stdio: ['pipe', 'pipe', 'pipe']});
  let output = '';
  for (const stream of [proxy.stdout, proxy.stderr]) {
    stream.on('data', chunk => {output += chunk;});
  }
  async function wait(text) {
    const until = Date.now() + 15000;
    while (!output.includes(text)) {
      if (proxy.exitCode !== null || Date.now() > until) throw new Error(output);
      await delay(60);
    }
  }
  let client;
  try {
    await wait('Harness listening');
    proxy.stdin.write('addons\n');
    await wait('Loaded addons: builtins, clock, commonjs, counter, limits, package, welcome');
    await delay(1200);
    client = connect('ScriptTest', 'hub.test', 25603);
    const tree = once(client, 'declare_commands', {signal: AbortSignal.timeout(10000)});
    const welcome = waitFor(client, 'Hi, ScriptTest!');
    await waitFor(client, 'Connected to hub');
    await welcome;
    const [packet] = await tree;
    const roots = packet.nodes[packet.rootIndex].children.map(i => packet.nodes[i].extraNodeData.name);
    for (const name of ['welcome', 'welcomeas', 'count', 'clock', 'package', 'builtin']) {
      assert.ok(roots.includes(name));
    }
    const suggestions = once(client, 'tab_complete', {signal: AbortSignal.timeout(5000)});
    client.write('tab_complete', {transactionId: 81, text: '/welcomeas fo'});
    const [response] = await suggestions;
    assert.equal(response.transactionId, 81);
    assert.equal(response.matches[0].match, 'formal');
    await command(client, 'welcomeas formal', 'Welcome, ScriptTest.');
    await command(client, 'count 8', 'Check the arguments');
    await command(client, 'count 2', 'Count 2');
    await command(client, 'count 3', 'Count 5');
    assert.equal(require('./database.cjs').records(directory, 'counter')['@state'].value, 5);
    await command(client, 'clock', 'Server time');
    await command(client, 'package', 'ScriptTest via npm');
    await command(client, 'builtin', 'Node user ScriptTest');
    await command(client, 'common', 'CommonJS ScriptTest');
    await command(client, 'slow', 'temporarily unavailable');
    await delay(500);
    await command(client, 'recover', 'Isolate recovered');
    write('broken/index.ts', 'export const broken: = ;');
    proxy.stdin.write('reload\n');
    await wait('Previous revision remains active');
    await command(client, 'welcome', 'Hi, ScriptTest!');
    write('broken/index.ts', 'harness.command("fixed").executes((e, r) => { r.notice("fixed"); return 1; });');
    const refresh = once(client, 'declare_commands', {signal: AbortSignal.timeout(15000)});
    proxy.stdin.write('reload\n');
    await wait('Revision 2');
    await refresh;
    await command(client, 'fixed', 'fixed');
    const stopped = once(proxy, 'exit', {signal: AbortSignal.timeout(10000)});
    proxy.stdin.write('stop\n');
    assert.equal((await stopped)[0], 0);
    console.log('Embedded V8, TypeScript, Node packages, commands and reload checks passed');
  } finally {
    client?.end();
    if (proxy.exitCode === null) proxy.kill();
  }
}

run().catch(error => {console.error(error); process.exitCode = 1;});
