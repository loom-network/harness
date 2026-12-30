const fs = require('node:fs');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { connect, command, waitFor, delay, plain } = require('./client.cjs');
const assert = require('node:assert/strict');

const settings = {
  viewDistance: 6, chatFlags: 0, chatColors: true, skinParts: 127,
  mainHand: 1, enableTextFiltering: false, enableServerListing: true,
};

async function run() {
  const dir = fs.mkdtempSync('build/language-');
  const path = dir + '/harness.toml';
  const config = fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603');
  fs.writeFileSync(path, config);
  fs.mkdirSync(dir+'/lang');
  fs.mkdirSync(dir+'/addons/word/lang',{recursive:true});
  fs.mkdirSync(dir+'/addons/lang/word',{recursive:true});
  fs.writeFileSync(dir+'/lang/en_us.json',JSON.stringify({'travel.same':'Custom server <server>'}));
  fs.writeFileSync(dir+'/addons/word/lang/es_es.json',JSON.stringify({'word.hello':'Hola <player>'}));
  fs.writeFileSync(dir+'/addons/lang/word/en_us.json',JSON.stringify({'word.hello':'Welcome <player>'}));
  fs.writeFileSync(dir+'/addons/word/index.ts',`
    import {command, defineAddon, registerLang} from "harness";
    registerLang("en_us",{"word.hello":"Hello <player>", "word.custom":"<green>Custom <value></green>"});
    command("word").executes((event,ui)=>{
      ui.notify("info","word.hello",{player:event.name});
      return 1;
    });
    command("custom").argument("value","greedy").executes((event,ui)=>{
      ui.notify("warning","word.custom",{value:String(event.arguments.value)});
      return 1;
    });
    export default defineAddon({capabilities:["ui"]});
  `);
  const proxy=spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let client;
  try {
    await delay(1400);
    client=connect('LangTester','hub.test',25603);
    await waitFor(client,'Connected to hub');
    await command(client,'word','Welcome LangTester');
    await command(client,'hub','Custom server hub');
    await command(client,'custom','/custom <value>');
    const message=once(client,'system_chat',{signal:AbortSignal.timeout(7000)});
    await command(client,'custom <red>Literal','Custom <red>Literal');
    assert.ok(JSON.stringify((await message)[0].content).includes('green'));
    const repeated=once(client,'action_bar',{signal:AbortSignal.timeout(7000)});
    client.write('chat_command',{command:'custom <red>Literal'});
    assert.match(plain((await repeated)[0].text),/Custom <red>Literal/);
    client.write('settings',{...settings,locale:'es_es'});
    await command(client,'word','Hola LangTester');
    await command(client,'hub','Ya estás en hub');
    await command(client,'custom fallback','Custom fallback');
    console.log('Localized overrides, custom keys, safe placeholders, usage and duplicate suppression passed');
  } finally {
    client?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
