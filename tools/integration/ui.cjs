const fs = require('node:fs');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { connect, waitFor, delay, command } = require('./client.cjs');
const data = require('../../../loom/tools/stress/build/node_modules/minecraft-data')('1.21.1');

const dir = fs.mkdtempSync('build/ui-');
const path = dir + '/harness.toml';
const config = fs.readFileSync('build/fixture.toml', 'utf8').replace('25600', '25603');
const next = (client, event) => once(client, event, {signal: AbortSignal.timeout(9000)})
  .then(([packet]) => packet);

async function soundEffect(client) {
  const deadline = AbortSignal.timeout(9000);
  for await (const [packet] of require('node:events').on(client,'sound_effect',{signal:deadline})) {
    if (JSON.stringify(packet.sound).includes('block.note_block.pling')) return packet;
  }
}

const {click, update} = require('./menu.cjs');

async function open(client, text, previous, slot) {
  const window = next(client, 'open_window');
  const contents = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('Missing virtual menu contents')), 9000);
    function receive(packet) {
      if (packet.windowId < 101 || packet.windowId === previous?.windowId) return;
      clearTimeout(timer);
      client.off('window_items', receive);
      resolve(packet);
    }
    client.on('window_items', receive);
  });
  if (text) client.write('chat_command', {command: text});
  else click(client, previous, slot);
  const view = await window;
  const grid = await contents;
  assert.equal(grid.windowId, view.windowId);
  return {view, grid};
}

async function run(){
  fs.writeFileSync(path, config);
  fs.mkdirSync(dir+'/addons');
  fs.cpSync('extensions/network-selector',dir+'/addons/selector',{recursive: true});
  fs.mkdirSync(dir+'/addons/visuals');
  fs.writeFileSync(dir+'/addons/visuals/index.js',`
    import { command, defineAddon, mm } from 'harness';
    command('resume').executes((event,ui)=>{
      ui.form({id:'resume',title:'Across servers',resume_on_switch:true,fields:[
        {name:'first',label:'First',input:{type:'toggle'}},
        {name:'last',label:'Last',input:{type:'text'}}]});
      return 1;
    });
    command('returntest').executes((event,ui)=>{
      ui.menu({id:'previous',title:'Previous',rows:1,buttons:[
        {slot:0,item:{material:'paper'},action:'edit'}]});
      return 1;
    });
    harness.on('menu_click',(event,ui)=>{
      if (event.interaction.action==='edit') ui.form({id:'input',title:'Enter',return_to_menu:true,
        fields:[{name:'test',label:'Value',input:{type:'text'}}]});
    });
    command('rename').executes((event,ui) => {
      ui.form({id:'rename', title:'Rename', fields: [
        {name:'name',label:'Name',input:{type:'anvil',min:2,max:20}},
        {name:'color',label:'Color',input:{type:'clickable',options:['green','blue']}},
      ]});
      return 1;
    });
    command('survey').executes((event, ui) => {
      ui.form({id: 'survey', title: 'Survey', fields: [
        {name:'join', label:'Join?', input:{type:'toggle'}},
        {name:'team', label:'Team', input:{type:'choice', options:['red','blue']}, when:{field:'join',equals:true}},
        {name:'level',label:'Level',input:{type:'slider',min:0,max:10,step:2}},
        {name:'note',label:'Note',input:{type:'text',min:2,max:6}},
      ]});
      return 1;
    });
    harness.on('form_submit', (event,ui) => ui.notice(JSON.stringify(event.interaction.submission.values)));
    harness.on('form_cancel', (event,ui) => ui.notice(event.interaction.submission.reason));
    command('maptest').executes((event, ui) => {
      ui.effect({type:'map',image:{id:1000000000,qr:'Harness'}});
      ui.menu({id:'gallery',title:'Gallery',rows:1,buttons:[
        {slot:0,item:{material:'filled_map',map_id:1000000000},action:'view'}]});
      return 1;
    });
    command('packtest').executes((event,ui) => {
      ui.effect({type:'pack',pack:{id:'bfeb60b8-b438-4af9-aa7e-2777bc860b5d',
        url:'https://example.org/test.zip',sha1:'0'.repeat(40), prompt:mm('<gold>Download</gold>')}});
      return 1;
    });
    harness.on('pack_status',(event,ui)=>{
      ui.notice(event.argument);
      if (event.argument.endsWith(' loaded')) ui.effect({type:'remove_pack',id:event.argument.split(' ')[0]});
    });
    command('scene').argument('x','double').argument('y','double').argument('z','double').executes((event,ui) => {
      ui.sidebar(mm("<gold>Network</gold>"),["First line","Second line"]);
      ui.display({id:"guide",position:[event.arguments.x,event.arguments.y,event.arguments.z],
        content:{type:"npc",npc:{name:"Guide",equipment:{0:{material:"compass"}}}}});
      ui.effect({type:"team",team:{id:"net_01",players:[event.name],prefix:mm("<gold>Staff </gold>"),color:6}});
      ui.effect({type:"screen_effect",name:"NightVision",duration:80});
      ui.display({id:"label", position:[event.arguments.x,event.arguments.y,event.arguments.z], billboard:3, hitbox:[1,1],
        content:{type:"text",text:mm("<aqua>Click me</aqua>")}});
      return 1;
    });
    harness.on("display_click",(event,ui) => {
      ui.notice(event.argument + " " + event.arguments.action);
      ui.hideDisplay(event.argument);
      ui.hideDisplay("guide");
      ui.clearSidebar();
      ui.effect({type:"remove_team",id:"net_01"});
    });
    command('visuals').executes((event, ui) => {
      ui.chat(mm("<gold><bold>Hello <player></bold></gold>", {player:"<red>Literal"}));
      ui.chat({text: 'Rich', color:'aqua', hover: 'Info', click:{action:'suggest_command', value:'/network'}});
      ui.actionBar('Loading');
      ui.title('Ready', 'Welcome');
      ui.tab('Network','Footer');
      ui.bossBar('c558fe51-7be6-42ef-85ea-a12c7a663e87','Loading',0.5);
      ui.sound('block.note_block.pling');
      ui.effect({type:'particle', name:'heart', position:[0,64,0], count:2});
      return 1;
    });
    export default defineAddon({capabilities:['ui']});
  `);
  const proxy = spawn('target/debug/harness.exe', [path], {stdio:['pipe','pipe','pipe']});
  let client;
  try {
    await once(proxy.stderr, 'data', {signal: AbortSignal.timeout(10000)});
    proxy.stderr.on('data', data=>console.error(data.toString()));
    await delay(1200);
    client = connect('UiTester','hub.test',25603);
    await waitFor(client,'Connected to hub');
    const first=await open(client,'network');
    assert.equal(first.view.inventoryType,5);
    assert.equal(first.grid.items.length,90);
    assert.equal(first.grid.items[10].itemId,data.itemsByName.compass.id);
    assert.equal(first.grid.items[11].itemId,data.itemsByName.ender_pearl.id);
    assert.equal(first.grid.carriedItem.itemCount,0);
    const restore=next(client,'window_items');
    click(client,first.grid,10,1);
    assert.equal((await restore).items[10].itemId,data.itemsByName.compass.id);
    const stale=next(client,'window_items');
    click(client,{...first.grid,stateId:999},11);
    assert.equal((await stale).windowId,first.grid.windowId);
    const reopened = [];
    const track = packet => reopened.push(packet.windowId);
    client.on('open_window', track);
    client.on('close_window', track);
    const confirm = await update(client, first.grid, 11, 'lime_wool');
    const back = await update(client, confirm, 15, 'ender_pearl');
    const second = await update(client, back, 11, 'lime_wool');
    assert.deepEqual(reopened, []);
    client.off('open_window', track);
    client.off('close_window', track);
    const transfer=waitFor(client,'Connected to survival');
    click(client,second,11);
    await transfer;
    const names=['action_bar','set_title_text','set_title_subtitle','playerlist_header',
      'boss_bar','sound_effect','world_particles'];
    const rich=next(client,'system_chat');
    const effects=Promise.all(names.map(name=>name==='sound_effect'?soundEffect(client):next(client,name)));
    client.write('chat_command',{command:'visuals'});
    const [bar,title,subtitle,tab,boss,sound,particle]=await effects;
    const text = (await rich).content.value.extra.value.value[0];
    assert.equal(text.color.value, 'gold');
    assert.equal(text.extra.value.value[0].bold.value, 1);
    assert.equal(text.extra.value.value[0].extra.value.value[1].text.value, '<red>Literal');
    assert.equal(bar.text.value,'Loading');
    assert.equal(title.text.value,'Ready');
    assert.equal(subtitle.text.value,'Welcome');
    assert.equal(tab.header.value,'Network');
    assert.equal(boss.health,0.5);
    assert.equal(sound.volume,1);
    assert.equal(particle.amount,2);
    const location = next(client,'position');
    await command(client,'hub','Connected to hub');
    const search=await open(client,'network search survival');
    assert.equal(search.grid.items[10].itemId,data.itemsByName.ender_pearl.id);
    client.write('close_window',{windowId:search.grid.windowId});
    await command(client,'server','Available:');
    const spawned=[];
    const metadata=[];
    const scores=[];
    client.on('spawn_entity',packet=>spawned.push(packet));
    client.on('entity_metadata',packet=>metadata.push(packet));
    client.on('scoreboard_score',packet=>scores.push(packet));
    const show=next(client,'scoreboard_display_objective');
    const equipment=next(client,'entity_equipment');
    const teamPacket=next(client,'teams');
    const effectPacket=next(client,'entity_effect');
    const ready=next(client,'entity_metadata');
    const {x,y,z}=await location;
    client.write('chat_command',{command:'scene '+[x,y,z].join(' ')});
    await show;
    await ready;
    await delay(100);
    assert.equal((await teamPacket).team,'net_01');
    assert.equal((await effectPacket).duration,80);
    const guide=spawned.find(p=>p.type===data.entitiesByName.player.id);
    assert.equal((await equipment).entityId,guide.entityId);
    assert.equal(scores.length,2);
    assert.equal(scores[0].display_name.value,'First line');
    const label=spawned.find(p=>p.type===data.entitiesByName.text_display.id);
    const box=spawned.find(p=>p.type===data.entitiesByName.interaction.id);
    assert.equal(metadata.find(p=>p.entityId===label.entityId).metadata.at(-1).key,23);
    const destroy=next(client,'entity_destroy');
    const clicked=waitFor(client,'label right');
    client.write('position',{x,y,z,onGround:true});
    client.write('use_entity',{target:box.entityId,mouse:0,hand:0,sneaking:false});
    await clicked;
    assert.deepEqual((await destroy).entityIds,[label.entityId,box.entityId]);
    const mapPacket=next(client,'map');
    const gallery=await open(client,'maptest');
    const map=await mapPacket;
    assert.equal(map.itemDamage,1000000000);
    assert.equal(map.data.length,16384);
    assert.equal(new Set(map.data).size,2);
    assert.equal(gallery.grid.items[0].itemId,data.itemsByName.filled_map.id);
    client.write('close_window',{windowId:gallery.grid.windowId});
    const offer=next(client,'add_resource_pack');
    client.write('chat_command',{command:'packtest'});
    const pack=await offer;
    const removed=next(client,'remove_resource_pack');
    const loaded=waitFor(client,' loaded');
    assert.equal(pack.uuid, 'bfeb60b8-b438-4af9-aa7e-2777bc860b5d');
    await loaded;
    assert.equal((await removed).uuid,pack.uuid);
    const previous=await open(client,'returntest');
    const input=waitFor(client,'Reply in chat');
    click(client,previous.grid,0);
    await input;
    const restored=next(client,'open_window');
    client.chat('return');
    const screen=await restored;
    assert.equal(screen.windowTitle.value,'Previous');
    client.write('close_window',{windowId:screen.windowId});
    const anvil=await open(client,'rename');
    assert.equal(anvil.view.inventoryType,8);
    assert.equal(anvil.grid.items.length,39);
    const edit=next(client,'set_slot');
    client.write('name_item',{name:'Beacon'});
    const patch=await edit;
    assert.equal(patch.slot,2);
    const choices=next(client,'system_chat');
    click(client,{...anvil.grid,stateId:patch.stateId},2);
    const prompt=(await choices).content.value.extra.value.value;
    const action=prompt[2].clickEvent.value.value.value;
    assert.match(action,/^\/harness_choice [a-f0-9-]+ 1$/);
    await command(client,action.slice(1),'{"color":"blue","name":"Beacon"}');
    const resume=await open(client,'resume');
    const answer=waitFor(client,'Reply in chat');
    click(client,resume.grid,0);
    await answer;
    const resumed=waitFor(client,'Reply in chat');
    await command(client,'server survival','Connected to survival');
    await resumed;
    const formDone=waitFor(client,'{"first":true,"last":"done"}');
    client.chat('done');
    await formDone;
    await command(client,'hub','Connected to hub');
    const survey=await open(client,'survey');
    const team=await open(client,null,survey.grid,0);
    const level=waitFor(client,'Level');
    click(client,team.grid,1);
    await level;
    const invalid=waitFor(client,'Use increments');
    client.chat('3');
    await invalid;
    const note=waitFor(client,'Note');
    client.chat('4');
    await note;
    const completed=waitFor(client,'{"join":true,"level":4,"note":"done","team":"blue"}');
    client.chat('done');
    await completed;
    const cancelled=await open(client,'survey');
    const closed=waitFor(client,'closed');
    client.write('close_window',{windowId:cancelled.grid.windowId});
    await closed;
    console.log('Menus, transfers, HUD, forms, maps and pack checks passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch(error => {console.error(error);process.exitCode=1;});
