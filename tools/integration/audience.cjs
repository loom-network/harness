const fs = require('node:fs');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { connect, waitFor, delay, command } = require('./client.cjs');
function messages(client) {
  const lines = [];
  client.on('system_chat', packet => {
    const children = packet.content.value?.extra?.value?.value;
    if (children) lines.push(JSON.stringify(children));
  });
  return lines;
}

async function run() {
  const dir = fs.mkdtempSync('build/audience-');
  const path = dir + '/harness.toml';
  const config = fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603');
  fs.writeFileSync(path, config);
  fs.cpSync('extensions/announcements',dir + '/addons/announcements',{recursive:true});
  fs.cpSync('extensions/global-chat',dir + '/addons/global-chat',{recursive:true});
  fs.mkdirSync(dir + '/addons/clock');
  fs.writeFileSync(dir + '/addons/clock/index.js', `
    import {command, defineAddon} from 'harness';
    command('profiletest').executes((event,ui) => {
      const current = event.network.players.find(p=>p.id===event.player);
      ui.notice([current.server,current.previous_server,current.session===event.session,
        !!event.network.settings,event.permissions.includes("harness.announce")].join(" "));
      return 1;
    });
    command("probe").run(ctx => {
      ctx.ui.notice("Custom " + ctx.sender.hasPermission("custom.permission"));
    });
    command('publish').executes((event,ui)=>{
      ui.publish("hello",{value:7},"math");
      return 1;
    });
    command('clock').executes((event, ui) => {
      ui.schedule("cancelled",100);
      ui.cancelTimer("cancelled");
      ui.schedule("test",150,{value:3});
      return 1;
    });
    harness.on('timer', (event, ui) => {
      if (event.argument === "test") ui.call("math",1,"double",event.arguments,event.event_id);
      else ui.notice("Cancelled timer ran");
    });
    harness.on('service_reply', (event, ui) => ui.notice("Result " + event.arguments.value));
    harness.on("server_timer", (event,ui) => ui.broadcast({}, {type:"action_bar",text:"timer "+event.server}));
    export default defineAddon({requires:{math:1},jobs:[{id:"clock",every_seconds:1,server:"hub"}],
      capabilities:["timers","services","network","ui"]});
  `);
  fs.mkdirSync(dir + '/addons/config');
  fs.writeFileSync(dir+'/addons/config/global-chat.json',JSON.stringify({version:1,globalByDefault:true}));
  fs.writeFileSync(dir + '/addons/config/math.json', JSON.stringify({version:1, factor:2}));
  fs.mkdirSync(dir + '/addons/math');
  fs.writeFileSync(dir + '/addons/math/index.js', `
    import {defineAddon} from 'harness';
    harness.on("channel",(event,ui)=>ui.notice(event.arguments.sender+" published "+event.arguments.payload.value));
    harness.on("service",(event,ui) => ui.reply(event.arguments.call.data.value * event.config.multiplier));
    export default defineAddon({provides:{math:1},subscriptions:["hello"],capabilities:["services"],
      settings:{version:2,defaults:{multiplier:1},migrations:{1:{factor:"multiplier"}}}});
  `);
  const proxy = spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let speaker, listener;
  try {
    await delay(1600);
    speaker = connect('Speaker','hub.test',25603);
    await waitFor(speaker,'Connected to hub');
    const [timer] = await once(speaker,'action_bar',{signal:AbortSignal.timeout(5000)});
    assert.equal(timer.text.value,"timer hub");
    listener = connect('Listener','hub.test',25603);
    await waitFor(listener,'Connected to hub');
    await command(listener,'server survival','Connected to survival');
    await command(listener,'profiletest','survival hub true true false');
    const notices = [];
    speaker.on("system_chat",packet=>notices.push(require("./client.cjs").plain(packet.content)));
    await command(speaker,"clock","Result 6");
    await command(speaker,"publish","clock published 7");
    assert.equal(notices.includes("Cancelled timer ran"),false);
    const a = messages(speaker);
    const b = messages(listener);
    speaker.chat('NetworkChat<red>');
    await delay(400);
    for (const lines of [a,b]) {
      assert.equal(lines.filter(line=>line.includes('NetworkChat<red>')).length,1);
    }
    await command(speaker,"probe","Custom false");
    await require("./operator.cjs").operator(speaker,"hub",true);
    await command(speaker,"probe","Custom true");
    const complete=once(speaker,'tab_complete',{signal:AbortSignal.timeout(5000)});
    speaker.write('tab_complete',{transactionId:9,text:'/announce group net'});
    const [suggestions]=await complete;
    assert.equal(suggestions.matches[0].match,'network');
    assert.ok(JSON.stringify(suggestions.matches[0].tooltip).includes('survival'));
    await command(speaker,'announce server survival OnlySurvival','Queued for 1 players.');
    await command(speaker,'announce group network BothServers','Queued for 2 players.');
    await command(speaker,'announce all Everyone','Queued for 2 players.');
    await delay(300);
    assert.equal(a.some(line=>line.includes('OnlySurvival')),false);
    assert.equal(b.some(line=>line.includes('OnlySurvival')),true);
    for (const lines of [a,b]) {
      assert.equal(lines.filter(line=>line.includes('BothServers')).length,1);
      assert.equal(lines.filter(line=>line.includes('Everyone')).length,1);
    }
    listener.write('chat_command',{command:'announce all Unauthorized'});
    await delay(300);
    assert.equal([...a,...b].some(line=>line.includes('Unauthorized')),false);
    await command(speaker,'server survival','Connected to survival');
    await command(speaker,'profiletest','survival hub true true false');
    await command(speaker,'announce all Denied','permission to use');
    await command(speaker,"probe","Custom false");
    console.log('Audience, global chat, server operator access, profiles and timers passed');
  } finally {
    speaker?.end();
    listener?.end();
    proxy.kill();
  }
}
run().catch(error=>{ console.error(error); process.exitCode=1; });
