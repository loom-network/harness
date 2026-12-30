const fs = require('node:fs');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { connect, delay, command, waitFor } = require('./client.cjs');

async function run() {
  const dir = fs.mkdtempSync('build/world-');
  const path = dir + '/harness.toml';
  fs.writeFileSync(path, fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603'));
  fs.cpSync('extensions/waypoints',dir+'/addons/waypoints',{recursive:true});
  fs.mkdirSync(dir+'/addons/inspect');
  fs.writeFileSync(dir+'/addons/inspect/index.js',`
    import {command, defineAddon, on} from 'harness';
    command('inspect').argument('operation','word').executes((event,ui)=>{
      ui.world("result",{type:event.arguments.operation});
      return 1;
    });
    on("world_result",(event,ui)=>ui.notice(JSON.stringify(event.arguments)));
    export default defineAddon({capabilities:['loom']});
  `);
  const proxy = spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let client;
  try {
    await delay(1400);
    client = connect('Traveler','hub.test',25603);
    await waitFor(client,'Connected to hub');
    await command(client,'inspect snapshot','minecraft:overworld');
    await command(client,'inspect inventory','"value":[');
    await command(client,'inspect nearby','"value":[');
    await command(client,'inspect block','minecraft:grass_block');
    await command(client,'sethome base','Saved base');
    const storage = require('./database.cjs').records(dir, 'waypoints');
    const home = storage['document/places/' + client.uuid + '.base'].value;
    assert.equal(home.server,'hub');
    const suggestions = require('node:events').once(client, 'tab_complete', {signal:AbortSignal.timeout(5000)});
    client.write('tab_complete', { transactionId:1, text:'/home b' });
    assert.equal((await suggestions)[0].matches[0].match, 'base');
    await command(client,'server survival','Connected to survival');
    const arrived = waitFor(client,'Arrived at waypoint.');
    await command(client,'home base','Connected to hub');
    await arrived;
    await command(client,'delhome base','Deleted base');
    await command(client,'home base','Unknown waypoint.');
    console.log("Loom world operations and cross-server waypoints passed");
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
