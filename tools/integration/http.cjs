const fs = require('node:fs');
const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {createServer} = require('node:http');
const {once} = require('node:events');
const {connect,command,delay,waitFor} = require('./client.cjs');

async function run() {
  const dir=fs.mkdtempSync('build/http-');
  const path=dir+'/harness.toml';
  const requests=[];
  const api=createServer((request,response)=>{
    const buffers=[];
    request.on('data',part=>buffers.push(part));
    request.on('end',()=>{
      requests.push({method:request.method,url:request.url,body:Buffer.concat(buffers).toString()});
      response.writeHead(200,{'content-type':'application/json'});
      response.end(JSON.stringify({message:'ok'}));
    });
  });
  api.listen(0,'127.0.0.1');
  await once(api,'listening');
  const origin='http://127.0.0.1:'+api.address().port;
  const config=fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603');
  fs.writeFileSync(path,config + `
[endpoints.test]
url = "${origin}/get"
addon = "test"
[endpoints.post]
url = "${origin}/post"
addon = "test"
post = true
[endpoints.forbidden]
url = "${origin}/forbidden"
addon = "someone_else"
`);
  fs.mkdirSync(dir+'/addons/test',{recursive:true});
  fs.writeFileSync(dir+'/addons/test/index.js',`
    import {command, defineAddon,on} from 'harness';
    command("fetchtest").argument("endpoint","word").executes((event,ui) => {
      const name = event.arguments.endpoint;
      ui.http("test",name,name==="post" ? {player:event.name} : undefined);
      return 1;
    });
    on("http_result",(event,ui) => ui.notice(JSON.stringify(event.arguments)));
    export default defineAddon({capabilities:["http"]});
  `);
  const proxy=spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let client;
  try {
    await delay(1500);
    client=connect('WebTester','hub.test',25603);
    await waitFor(client,'Connected to hub');
    await command(client,'fetchtest test','"message":"ok"');
    await command(client,'fetchtest post','"message":"ok"');
    await command(client,'fetchtest forbidden','"error":"unavailable"');
    assert.deepEqual(requests,[
      {method:'GET',url:'/get',body:''},
      {method:'POST',url:'/post',body:'{"player":"WebTester"}'},
    ]);
    console.log('Scoped local HTTP and webhook requests passed');
  } finally {
    api.close();
    client?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
