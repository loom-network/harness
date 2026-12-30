const fs = require('node:fs');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { command, connect, delay, waitFor } = require('./client.cjs');
const assert = require('node:assert/strict');

const env = { ...process.env, HARNESS_JAVA: process.env.LOOM_STRESS_JAVA };
const config = fs.readFileSync('build/fixture.toml', 'utf8').replace('25600', '25603');
async function start(command,args) {
  const child = spawn(command,args,{ env, stdio:['pipe','pipe','pipe'] });
  try {
    await once(child.stderr,'data',{signal:AbortSignal.timeout(10000)});
    child.stderr.on('data',data=>console.error(data.toString()));
    return child;
  } catch(error) {
    child.kill();
    throw error;
  }
}

async function suggest(client, transactionId, text) {
  const next = once(client, 'tab_complete', { signal: AbortSignal.timeout(5000) });
  client.write('tab_complete', { transactionId, text });
  const [packet] = await next;
  assert.equal(packet.transactionId, transactionId);
  return packet.matches.map(entry => entry.match);
}

async function checkTree(client, packet) {
  const children = node => node.children.map(index => packet.nodes[index]);
  const node = (parent, name) => children(parent).find(n => n.extraNodeData.name === name);
  const root = packet.nodes[packet.rootIndex];
  const party = node(root, 'party');
  const names = children(party).map(n => n.extraNodeData.name).sort();
  assert.deepEqual(names, ['create','disband','invite','join','kick','leader','leave','list','server']);
  const member = node(node(party, 'invite'), 'member');
  assert.equal(member.extraNodeData.parser, 'brigadier:string');
  assert.equal(member.extraNodeData.suggestionType, 'minecraft:ask_server');
  assert.deepEqual(await suggest(client, 11, '/party '), names);
  assert.deepEqual(await suggest(client, 12, '/party in'), ['invite']);
  assert.deepEqual(await suggest(client, 13, '/party invite Be'), ['Beta']);
  assert.deepEqual(await suggest(client, 14, '/party server sur'), ['survival']);
  assert.deepEqual(await suggest(client, 15, '/friend '), ['accept','add','list','remove']);
  assert.deepEqual(await suggest(client, 16, '/privacy h'), ['hidden']);
  assert.deepEqual(await suggest(client, 17, '/tell Be'), ['Beta']);
}

async function run() {
  const dir = fs.mkdtempSync('build/extension-');
  const file = dir + '/harness.toml';
  fs.writeFileSync(file,config);
  fs.mkdirSync(dir+'/addons');
  fs.cpSync('extensions/matchmaking',dir+'/addons/matchmaking',{recursive:true});
  fs.copyFileSync('extensions/social/build/libs/harness-social-1.0.0.jar',dir+'/addons/social.jar');
  let proxy, a, b;
  try {
    proxy = await start(process.env.HARNESS_TEST_EXE || 'target/debug/harness.exe',[file]);
    proxy.stdout.on('data', data=>console.log(data.toString()));
    await delay(1200);
    a = connect('Alpha','hub.test',25603);
    const tree=once(a,'declare_commands',{signal:AbortSignal.timeout(10000)});
    b = connect('Beta','survival.test',25603);
    await Promise.all([waitFor(a,'Connected to hub'),waitFor(b,'Connected to survival')]);
    await command(a,'players','Beta (survival)');
    await checkTree(a, (await tree)[0]);
    const refreshed = once(a,'declare_commands',{signal:AbortSignal.timeout(10000)});
    proxy.stdin.write('list\naddons\nreload\n');
    await checkTree(a, (await refreshed)[0]);
    const completion=once(a,'tab_complete',{signal:AbortSignal.timeout(5000)});
    a.write('tab_complete',{transactionId:7,text:'/msg Be'});
    const [response]=await completion;
    assert.equal(response.transactionId,7);
    assert.equal(response.matches[0].match,'Beta');
    const message = waitFor(b,'From Alpha: test');
    const receipt = waitFor(a,'Delivered to Beta');
    await command(a,'msg Beta test','Message queued');
    await message;
    await receipt;
    await command(b,'privacy hidden','Visibility: hidden');
    const filtered=once(a,'tab_complete',{signal:AbortSignal.timeout(5000)});
    a.write('tab_complete',{transactionId:8,text:'/msg Be'});
    assert.deepEqual((await filtered)[0].matches,[]);
    await command(b,'privacy public','Visibility: public');
    await command(b,'hub','Connected to hub');
    await command(a,'friend add Beta','Friend request sent');
    await command(b,'friend accept Alpha','Friend added');
    const menu=once(a,'window_items',{signal:AbortSignal.timeout(6000)});
    a.write('chat_command',{command:'social'});
    const [friends]=await menu;
    assert.equal(friends.items.length,54);
    assert.ok(friends.items[0].itemCount>0);
    a.write('close_window',{windowId:friends.windowId});
    await command(a,'party create','Party created');
    await command(a,'party invite Beta','Party invitation sent');
    assert.deepEqual(await suggest(b, 18, '/party join A'), ['Alpha']);
    await command(b,'party join Alpha','Joined party');
    assert.deepEqual(await suggest(a, 19, '/party kick B'), ['Beta']);
    if(process.env.HARNESS_PACK_TEST==='1'){
      const declined=connect('DeclinePack','hub.test',25603);
      try {
        await waitFor(declined,'Connected to hub');
        await command(a,'party invite DeclinePack','Party invitation sent');
        await command(declined,'party join Alpha','Joined party');
        const cancelled=Promise.all([a,b,declined].map(client=>waitFor(client,'Party transfer cancelled')));
        await command(a,'party server survival','Preparing party');
        await cancelled;
        await delay(1200);
        await command(a,'players','DeclinePack (hub)');
        await command(declined,'party leave','Left party');
      } finally {
        declined.end();
      }
    }
    const transfers = Promise.all([waitFor(a,'Connected to survival'),waitFor(b,'Connected to survival')]);
    await command(a,'party server survival','Preparing party');
    await transfers;
    const friendsBefore = require("./database.cjs").records(dir, "social");
    assert.ok(friendsBefore["document/players/" + a.uuid].value.value.friends.includes(b.uuid));
    await command(b,'block Alpha','Player blocked');
    await command(a,'msg Beta ignored','Message unavailable');
    const rows = require('./database.cjs').records(dir, 'social');
    const profile = rows['document/players/' + a.uuid].value;
    assert.ok(!profile.value.friends.includes(b.uuid));
    assert.ok(rows["document/players/" + b.uuid].value.value.blocked.includes(a.uuid));
    assert.ok(rows['document/parties/' + profile.partyId].value.value.includes(b.uuid));
    assert.equal(profile.party, undefined);
    console.log('Optional extension checks passed');
  } finally {
    a?.end();
    b?.end();
    proxy?.kill();
  }
}

run().catch(error=>{console.error(error);process.exitCode=1;});
