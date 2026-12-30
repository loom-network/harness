const fs = require('node:fs');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { randomBytes } = require('node:crypto');
const assert = require('node:assert/strict');
const { connect, waitFor, command, delay } = require('./client.cjs');

const token = randomBytes(32).toString('hex');
const env = { ...process.env, HARNESS_JAVA:process.env.LOOM_STRESS_JAVA, HARNESS_ADMIN_TOKEN:token };
const port=25603;
const path=fs.mkdtempSync('build/commands-');
const file=path+'/config.toml';
const config=fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603')
  .replace('offline_fixture = true','offline_fixture = true\nadmin_listen = "127.0.0.1:25614"');
const modulePath='sdk/java/host/build/libs/example-addon.jar';
const addon=path+'/addons/example.jar';
async function suggest(client,id,text) {
  const next=once(client,'tab_complete',{ signal:AbortSignal.timeout(5000) });
  client.write('tab_complete',{transactionId:id,text});
  const [result]=await next;
  assert.equal(result.transactionId,id);
  return result;
}

async function reload() {
  return fetch('http://127.0.0.1:25614/reload',{
    method:'POST',headers:{authorization:'Bearer '+token},signal:AbortSignal.timeout(10000)
  });
}

async function run() {
  fs.writeFileSync(file,config);
  fs.mkdirSync(path+"/addons");
  fs.copyFileSync(modulePath,addon);
  const proxy=spawn('target/debug/harness.exe',[file],{env,stdio:['ignore','ignore','pipe']});
  let client;
  try {
    await once(proxy.stderr,'data',{signal:AbortSignal.timeout(15000)});
    proxy.stderr.on('data',data=>console.log(data.toString()));
    await delay(1000);
    client=connect('CommandCheck','example.test',port);
    const tree=once(client,'declare_commands',{signal:AbortSignal.timeout(10000)});
    await waitFor(client,'Connected to survival');
    const [packet]=await tree;
    const roots=packet.nodes[packet.rootIndex].children.map(i=>packet.nodes[i]);
    const names=roots.map(node=>node.extraNodeData.name);
    assert.ok(names.includes('server') && names.includes('example') && names.includes('say') ||
      names.includes('server') && names.includes('example') && names.includes('help'));
    assert.ok(!names.includes('restricted'));
    const alias=roots.find(node=>node.extraNodeData.name==='ex');
    assert.equal(packet.nodes[alias.redirectNode].extraNodeData.name,'example');
    const example=roots.find(node=>node.extraNodeData.name==='example');
    const amount=example.children.map(i=>packet.nodes[i]).find(n=>n.extraNodeData.name==='amount');
    assert.equal(amount.extraNodeData.parser,'brigadier:integer');
    assert.equal(amount.extraNodeData.properties.min,1);
    assert.equal(amount.extraNodeData.properties.max,5);
    const suggestion=await suggest(client,23,'/server hu');
    assert.deepEqual([suggestion.start,suggestion.length],[8,2]);
    assert.equal(suggestion.matches[0].match,'hub');
    const rootsMatch=await suggest(client,25,'/se');
    assert.ok(rootsMatch.matches.some(value=>value.match==='server'));
    const both=await suggest(client,26,'/h');
    assert.ok(both.matches.some(value=>value.match==='hub'));
    assert.ok(both.matches.some(value=>value.match==='help'));
    const colors=await suggest(client,27,'/colors g');
    assert.deepEqual(colors.matches.map(value=>value.match),['gold','green']);
    await command(client,'each @s','Target '+client.uuid);
    await command(client,'restricted','permission to use');
    await command(client,'example 0','Check the arguments');
    await command(client,'example 3','Welcome CommandCheck 1');
    const answer=waitFor(client,'Available:');
    client.write('chat_command_signed',{command:'server',timestamp:BigInt(Date.now()),salt:0n,
      argumentSignatures:[],messageCount:0,acknowledged:Buffer.alloc(3)});
    await answer;
    const backend=await suggest(client,24,'/help ');
    assert.ok(Array.isArray(backend.matches));
    await command(client,'hub','Connected to hub');
    fs.writeFileSync(path+'/addons/incompatible.jar','bad jar');
    assert.equal((await reload()).status,400);
    await command(client,'ex','Welcome CommandCheck 2');
    fs.unlinkSync(path+"/addons/incompatible.jar");
    assert.equal((await reload()).status,200);
    await command(client,'example','Welcome CommandCheck 3');
    await command(client,'visit','Visit 1');
    await command(client,'visit','Visit 2');
    const { operator } = require("./operator.cjs");
    await operator(client, "hub", true, "restricted");
    await command(client,'restricted','Welcome CommandCheck 4');
    assert.ok((await suggest(client,28,'/restr')).matches.some(item=>item.match==='restricted'));
    await operator(client, "hub", false, "restricted");
    await command(client,'restricted','permission to use');
    assert.ok(!(await suggest(client,29,'/restr')).matches.some(item=>item.match==='restricted'));
    const rows = require('./database.cjs').records(path, 'example');
    assert.equal(rows['@state'].value, 4);
    assert.equal(rows['document/visits/' + client.uuid].value.count, 2);
    console.log('Command packet, addon and reload checks passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}

run().catch(error=>{console.error(error);process.exitCode=1;});
