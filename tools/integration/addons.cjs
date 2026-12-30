const fs = require('node:fs');
const assert = require('node:assert/strict');
const {spawn,execFileSync} = require('node:child_process');
const {once} = require('node:events');
const {connect,command,waitFor,delay} = require('./client.cjs');

async function run() {
  const dir = fs.mkdtempSync('build/addons-');
  const path = dir+'/harness.toml';
  const config = fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603');
  fs.writeFileSync(path, config);
  for(const id of ['ranks','quests']) fs.cpSync('extensions/'+id,dir+'/addons/'+id,{recursive:true});
  execFileSync(process.execPath,['tools/addons/create.cjs','hello',dir+'/addons']);
  const proxy=spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let client;
  try {
    await delay(1800);
    client=connect('Alpha','hub.test',25603);
    await waitFor(client,'Connected to hub');
    await command(client,'rank','Rank Member');
    const team=once(client,'teams',{signal:AbortSignal.timeout(6000)});
    await require("./operator.cjs").operator(client,"hub",true);
    await command(client,'rank set Alpha moderator','Set rank to Mod');
    await require("./operator.cjs").operator(client,"hub",false);
    assert.equal((await team)[0].players[0],'Alpha');
    await command(client,'rank','Rank Mod');
    const title=once(client,'set_title_text',{signal:AbortSignal.timeout(10000)});
    await command(client,'server survival','Connected to survival');
    assert.ok(JSON.stringify((await title)[0]).includes('Explorer'));
    const quest=once(client,'window_items',{signal:AbortSignal.timeout(6000)});
    client.write('chat_command',{command:'quests'});
    const [grid]=await quest;
    assert.equal(grid.items[0].itemId,grid.items[1].itemId);
    client.write('close_window',{windowId:grid.windowId});
    const greeting=once(client,'system_chat',{signal:AbortSignal.timeout(6000)});
    client.write('chat_command',{command:'hello'});
    assert.ok(JSON.stringify((await greeting)[0]).includes('Hello'));
    const {records} = require("./database.cjs");
    const rank = records(dir,"ranks")["document/assignments/" + client.uuid].value;
    assert.equal(rank.rankId, "moderator");
    assert.equal(rank.rank, undefined);
    assert.ok(records(dir,"quests")["document/progress/" + client.uuid].value.explorer);
    console.log('Ranks, explorer progress, generated TypeScript addon and MiniMessage passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
