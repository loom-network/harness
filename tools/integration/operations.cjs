const fs=require('node:fs');
const {spawn,execFileSync}=require('node:child_process');
const {once}=require('node:events');
const {randomBytes}=require('node:crypto');
const assert=require('node:assert/strict');
const {connect,waitFor,command,delay}=require('./client.cjs');

const file='build/operations.toml';
const exe='target/debug/harness.exe';
const token=randomBytes(32).toString('hex');
const base='http://127.0.0.1:25614';
const options={env:{...process.env,HARNESS_ADMIN_TOKEN:token},encoding:'utf8',stdio:'pipe'};
const config=()=>fs.readFileSync('build/fixture.toml','utf8')
  .replace('25600','25603').replace('offline_fixture = true','offline_fixture = true\nadmin_listen = "127.0.0.1:25614"');

async function request(endpoint,method='GET') {
  return fetch(base+endpoint,{method,headers:{authorization:'Bearer '+token},signal:AbortSignal.timeout(5000)});
}

async function run(){
  const initial=config();
  fs.writeFileSync(file,initial);
  const proxy=spawn(exe,[file],options);
  let client;
  try {
    await once(proxy.stderr,'data',{signal:AbortSignal.timeout(10000)});
    await delay(1100);
    assert.equal((await fetch(base+'/metrics')).status,401);
    assert.equal((await fetch(base+'/reload',{method:'POST'})).status,401);
    client=connect('OpsCheck','hub.test',25603);
    await waitFor(client,'Connected to hub');
    const switching=waitFor(client,'Connected to survival');
    const preparing=waitFor(client,'Connecting to');
    client.write('chat_command',{command:'mode survival'});
    await preparing;
    fs.writeFileSync(file,initial.replace('survival = "survival"','survival = "hub"'));
    assert.equal((await (await request('/reload','POST')).json()).revision,2);
    await switching;
    fs.writeFileSync(file,'bad = true');
    assert.equal((await request('/reload','POST')).status,400);
    await command(client,'mode survival','Connected to hub');
    await command(client,'server absent','No eligible');
    const history=await (await request('/history/'+client.uuid)).json();
    assert.deepEqual(history.map(entry=>entry.revision),[2,2,1,1]);
    assert.equal(history[0].success,false);
    assert.ok(history[2].stages.some(s=>s.name==='configuration' && s.ms>0));
    const metrics=await (await request('/metrics')).text();
    assert.match(metrics,/harness_transfers_total\{outcome="success"\} 2/);
    assert.match(metrics,/harness_transfers_total\{outcome="failure"\} 1/);
    assert.match(metrics,/harness_config_revision 2/);
    assert.match(metrics,/harness_backend_tps\{server="hub"\}/);
    fs.writeFileSync(file,initial);
    assert.equal(JSON.parse(execFileSync(exe,[file,'reload'],options)).revision,3);
    console.log('Reload, history and telemetry checks passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}

run().catch(error=>{console.error(error);process.exitCode=1;});
