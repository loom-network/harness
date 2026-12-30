const { connect,delay } = require('../integration/client.cjs');
const { once } = require('node:events');
const { performance } = require('node:perf_hooks');

async function position(client, command) {
  const start=performance.now();
  const controller=new AbortController();
  const timer=setTimeout(()=>controller.abort(),15000);
  const signal=controller.signal;
  try {
    const next=Promise.race([
      once(client,'position',{signal}),
      once(client,'end',{signal}).then(()=>{throw Error('Disconnected')}),
    ]);
    if(command)client.write('chat_command',{command});
    await next;
    return performance.now()-start;
  } finally {
    clearTimeout(timer);
    controller.abort();
  }
}

async function trial(count,tag,host='hub.test') {
  const clients=[];
  const results={logins:[],switches:[],failedLogins:0,failedSwitches:0,disconnects:0};
  const names=Array.from({length:count},(_,i)=>'Bench'+tag+'x'+i);
  try {
    await Promise.all(names.map(async (name,index)=>{
      // Burst in batches to respect the proxy's shared loopback login limit.
      if(index>=24) await delay(10100*Math.floor(index/24));
      const client=connect(name,host,25600,true);
      clients.push(client);
      try {
        results.logins.push(await position(client));
        client.on('end',()=>{if(!client.closing)results.disconnects++;});
      } catch(error) {
        results.failedLogins++;
        client.end();
      }
    }));
    await delay(700);
    if(host==='network.test')return results;
    for(const target of ['survival','hub']) {
      const reader=clients.find(c=>c.socket && !c.socket.destroyed);
      if(reader) {
        reader.socket.pause();
        setTimeout(()=>reader.socket.resume(),400);
      }
      await Promise.all(clients.map(async client=>{
        if(client.socket.destroyed){results.failedSwitches++;return;}
        try {
          results.switches.push(await position(client,'server '+target));
        } catch(error) {
          results.failedSwitches++;
          client.end();
        }
      }));
      await delay(500);
    }
    await delay(2000);
    return results;
  } finally {
    for(const client of clients){client.closing=true;client.end();}
    await delay(900);
  }
}

module.exports={trial,position};
