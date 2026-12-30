const { spawn,execFileSync }=require('node:child_process');
const { once }=require('node:events');
const fs=require('node:fs');
const assert=require('node:assert/strict');
const {connect,waitFor,command,delay}=require('./client.cjs');
const nbt=require('../../../loom/tools/stress/build/node_modules/prismarine-nbt');

function consoleCommand(line) {
  fs.writeFileSync('build/fixture.command',line);
  return delay(450);
}

function status(id){
  return JSON.parse(execFileSync('target/debug/harness.exe',['build/fixture.toml','status',id],{encoding:'utf8'}));
}

async function snapshot(id){
  const path='build/state-fixture/survival/'+id+'.nbt';
  return nbt.simplify((await nbt.parse(fs.readFileSync(path))).parsed);
}

async function run(){
  const proxy=spawn('target/debug/harness.exe',['build/fixture.toml'],{stdio:['ignore','ignore','pipe']});
  let client;
  try {
    await once(proxy.stderr,'data',{signal:AbortSignal.timeout(10000)});
    await delay(1100);
    assert.equal(status('hub').stateProfile,status('survival').stateProfile);
    assert.ok(status('hub').stateProfile.startsWith('survival:'));
    client=connect('StateTest','hub.test');
    await waitFor(client,'Connected to hub');
    await consoleCommand('console hub item replace entity StateTest hotbar.0 with minecraft:diamond_sword');
    await consoleCommand('console hub enchant StateTest sharpness 3');
    await consoleCommand('console hub item replace entity StateTest armor.head with minecraft:diamond_helmet');
    await consoleCommand('console hub item replace entity StateTest hotbar.1 with minecraft:shulker_box[minecraft:container=[{slot:0,item:{id:"minecraft:diamond",count:7}}]]');
    await consoleCommand('console hub experience set StateTest 13 levels');
    await consoleCommand('console hub tp StateTest 4.5 -60 4.5');
    await command(client,'server survival','Connected to survival');
    await delay(700);
    const first=await snapshot(client.uuid);
    assert.equal(first.server,'survival');
    assert.equal(first.data.level,13);
    const items=first.data.items;
    assert.ok(items.some(item=>item.id==='minecraft:diamond_sword' && item.components['minecraft:enchantments']));
    assert.ok(items.some(item=>item.id==='minecraft:diamond_helmet'));
    assert.ok(items.some(item=>item.id==='minecraft:shulker_box' && item.components['minecraft:container']));
    await command(client,'hub','Connected to hub');
    await delay(600);
    const second=await snapshot(client.uuid);
    assert.equal(second.server,'hub');
    assert.deepEqual(second.data.items,items);
    assert.equal(second.data.level,13);
    assert.equal(second.data.x,4.5);
    client.end();
    await delay(1000);
    client=connect('StateTest','survival.test');
    await waitFor(client,'Connected to survival');
    await delay(500);
    const third=await snapshot(client.uuid);
    assert.deepEqual(third.data.items,items);
    assert.equal(third.data.level,13);
    assert.ok(third.sequence>second.sequence && second.sequence>first.sequence);
    const recovered=waitFor(client,'Connected to hub');
    await consoleCommand('crash survival');
    await recovered;
    await delay(700);
    const checkpoint=await snapshot(client.uuid);
    assert.equal(checkpoint.server,'hub');
    assert.deepEqual(checkpoint.data.items,items);
    assert.equal(checkpoint.data.level,13);
    assert.ok(checkpoint.sequence>third.sequence);
    console.log('Shared snapshot, reconnect and crash recovery checks passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
