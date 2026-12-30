const { spawn,execFileSync } = require('node:child_process');
const fs = require('node:fs');
const { randomUUID,randomBytes } = require('node:crypto');
const { once } = require('node:events');
const { connect,command,delay,waitFor,plain } = require('./client.cjs');
const assert = require('node:assert/strict');

const dir=fs.mkdtempSync('build/cluster-');
const env={...process.env,HARNESS_JAVA:process.env.LOOM_STRESS_JAVA,HARNESS_ADMIN_TOKEN:randomBytes(32).toString('hex'),
  HARNESS_CLUSTER_TOKEN:randomBytes(32).toString('hex')};
const exe='target/debug/harness.exe';
const first=dir+'/first.toml';
const second=dir+'/second.toml';
const base=fs.readFileSync('build/fixture.toml','utf8');
const nodes=[];
const storageErrors=[];
function config(port) {
  return base.replace('25600',port).replace('offline_fixture = true',
    'offline_fixture = true\nadmin_listen = "127.0.0.1:'+(port+20)+'"')+
    '\n[cluster]\naddress="127.0.0.1:25618"\nstate="'+dir+'/ledger.json"\nid="'+randomUUID()+'"\n'+
    'replacement="127.0.0.1:'+(port===25603?25604:25603)+'"\n';
}
async function launch(args) {
  const child=spawn(exe,args,{env,stdio:['ignore','ignore','pipe']});
  nodes.push(child);
  await once(child.stderr,'data',{signal:AbortSignal.timeout(15000)});
  child.stderr.on('data',d=>{
    const text = d.toString();
    if (/Concurrent store write|Store changed during|Storage transaction timed out/.test(text)) {
      storageErrors.push(text);
    }
    console.log(text);
  });
  return child;
}
function admin(...args) {
  return JSON.parse(execFileSync(exe,[first,...args],{env,encoding:'utf8'}));
}

async function capacityRace(){
  const players=['SlotA','SlotB','SlotC','SlotD','SlotE','SlotF'].map((name,index)=>
    connect(name,index<4?'survival.test':'hub.test',25603+index%2));
  const status=()=>admin('status','survival');
  try {
    await Promise.all(players.map((client,index)=>waitFor(client,index<4?'Connected to survival':'Connected to hub')));
    await delay(1200);
    assert.equal(status().players,4);
    const requests=players.slice(4).map(client=>new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(Error('Slot race timed out')),12000);
      client.on('system_chat',packet=>{
        const text=plain(packet.content);
        if(text.includes('Connected to survival')||text.includes('No eligible')||text.includes('still on')){
          clearTimeout(timer);
          resolve(text.includes('Connected to survival'));
        }
      });
      client.write('chat_command',{command:'server survival'});
    }));
    const result=await Promise.all(requests);
    assert.equal(result.filter(Boolean).length,1);
    assert.equal(status().players,5);
    assert.equal(status().reserved,0);
    await command(players[4+result.indexOf(false)],'server','Available:');
  } finally {
    players.forEach(client=>client.end());
  }
  await delay(1500);
  assert.equal(status().players,0);
}

async function sharedParty(){
  const a=connect('CrossAlpha','hub.test',25603);
  const b=connect('CrossBeta','hub.test',25604);
  try {
    await Promise.all([a,b].map(client=>waitFor(client,'Connected to hub')));
    await delay(1500);
    const relay=waitFor(b,'Across proxies');
    a.write('chat_command',{command:'relaytest'});
    await relay;
    await command(a,'party create','Party created');
    await command(a,'party invite CrossBeta','Party invitation sent');
    await command(b,'party join CrossAlpha','Joined party');
    const received=waitFor(b,'From CrossAlpha: hello');
    await command(a,'msg CrossBeta hello','Message queued');
    await received;
    const moved=Promise.all([a,b].map(client=>waitFor(client,'Connected to survival')));
    await command(a,'party server survival','Preparing party');
    await moved;
  } finally {
    a.end();
    b.end();
  }
}

async function run() {
  fs.writeFileSync(first,config(25603));
  fs.writeFileSync(second,config(25604));
  fs.mkdirSync(dir+'/addons');
  fs.copyFileSync('extensions/social/build/libs/harness-social-1.0.0.jar',dir+'/addons/social.jar');
  fs.mkdirSync(dir+'/addons/relaytest');
  fs.writeFileSync(dir+'/addons/relaytest/index.js',`
    import {command, defineAddon} from 'harness';
    command("relaytest").executes((event,reply)=>{
      reply.broadcast({server:"hub"},{type:"chat",text:"Across proxies"},event.event_id);
      return 1;
    });
    export default defineAddon({capabilities:["network","ui"]});
  `);
  let player,other;
  try {
    await launch([first,'coordinator']);
    await launch([first]);
    await launch([second]);
    await delay(1300);
    player=connect('ClusterTest','survival.test',25603);
    await waitFor(player,'Connected to survival');
    await delay(1000);
    const id=player.uuid;
    const duplicate=connect('ClusterTest','hub.test',25604);
    const [response]=await once(duplicate,'disconnect',{signal:AbortSignal.timeout(8000)});
    assert.match(response.reason,/already connected/);
    duplicate.end();
    assert.equal(admin('presence').online.length,1);
    admin('moderate','operator','mute',id,'test','4');
    await delay(1200);
    const muted=waitFor(player,'You are muted');
    player.chat('muted');
    await muted;
    await delay(4000);
    const chat=once(player,'player_chat',{signal:AbortSignal.timeout(5000)});
    player.chat('unmuted');
    assert.equal((await chat)[0].plainMessage,'unmuted');
    const transfer=once(player,'transfer',{signal:AbortSignal.timeout(10000)});
    admin('proxy-drain');
    const [destination]=await transfer;
    assert.equal(destination.port,25604);
    player.end();
    admin('proxy-reopen');
    await delay(1000);
    other=connect('ClusterTest','hub.test',25604);
    await waitFor(other,'Connected to survival');
    const kicked=once(other,'kick_disconnect',{signal:AbortSignal.timeout(8000)});
    admin('moderate','operator','kick',id,'test','0');
    assert.equal((await kicked)[0].reason.value,'Network session ended');
    const ledger=JSON.parse(fs.readFileSync(dir+'/ledger.json','utf8'));
    assert.equal(ledger.audit.length,2);
    await delay(1200);
    await capacityRace();
    await sharedParty();
    assert.deepEqual(storageErrors, []);
    console.log('Multi-proxy ownership, recovery, moderation, capacity and party checks passed');
  } finally {
    player?.end();
    other?.end();
    for(const child of nodes.reverse())child.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
