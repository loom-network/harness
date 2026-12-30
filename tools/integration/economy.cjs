const fs = require('node:fs');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { connect, delay, command, waitFor } = require('./client.cjs');

async function run() {
  const dir = fs.mkdtempSync('build/economy-');
  const path = dir + '/harness.toml';
  fs.writeFileSync(path, fs.readFileSync('build/fixture.toml','utf8').replace('25600','25603'));
  fs.cpSync('extensions/economy',dir + '/addons/economy',{recursive:true});
  const proxy = spawn('target/debug/harness.exe',[path],{stdio:['pipe','pipe','inherit']});
  let sender, receiver;
  try {
    await delay(1500);
    sender = connect('Sender','hub.test',25603);
    await waitFor(sender,'Connected to hub');
    receiver = connect('Receiver','hub.test',25603);
    await waitFor(receiver,'Connected to hub');
    await command(receiver,'server survival','Connected to survival');
    await command(sender,'reward','Daily reward 100');
    await command(sender,'reward','Next reward in');
    await command(sender,'pay Receiver 30','Paid 30 to Receiver');
    await command(sender,'pay Receiver 71','Insufficient funds.');
    await command(sender,'balance','Balance 70');
    await command(receiver,'balance','Balance 30');
    await command(sender,'mail send Receiver Hello','Mail sent to Receiver');
    await command(receiver,'mail','Sender: Hello');
    await command(receiver,'mail','Your mailbox is empty.');
    const opened = new Promise(resolve=>sender.on('window_items',p=> {
      if (p.windowId>=101) resolve(p);
    }));
    sender.write('chat_command',{command:'shop'});
    const window=await Promise.race([opened,delay(9000).then(()=>{throw Error("No shop")})]);
    const done = waitFor(sender,'Equipped Hearts');
    sender.write('window_click',{windowId:window.windowId,stateId:window.stateId,slot:10,
      mouseButton:0,mode:0,changedSlots:[],cursorItem:{itemCount:0}});
    await done;
    await command(sender,'balance','Balance 50');
    const { records } = require('./database.cjs');
    const entries=Object.values(records(dir, 'economy'));
    assert.ok(entries.some(item => item.value.owned?.includes('heart')));
    assert.equal(entries.filter(item=>item.expires>0).length,1);
    await command(sender,'auction sell heart 10','Listed ');
    const store=records(dir, 'economy');
    const lot=Object.keys(store).find(key=>key.startsWith('document/lots/')).split('/')[2];
    const suggestions = require('node:events').once(receiver, 'tab_complete', {signal:AbortSignal.timeout(6000)});
    receiver.write('tab_complete', {transactionId:42, text:'/auction bid '});
    assert.ok((await suggestions)[0].matches.some(value => value.match === lot));
    await command(receiver,'auction bid '+lot+' 15','Bid accepted.');
    await command(receiver,'balance','Balance 15');
    const bid = records(dir, 'economy')['document/lots/' + lot].value;
    assert.equal(bid.sellerId, sender.uuid);
    assert.equal(bid.bidderId, receiver.uuid);
    assert.equal(bid.seller, undefined);
    assert.equal(bid.bidder, undefined);
    await command(receiver,'auction collect '+lot,'Auction collection unavailable.');
    console.log('Rewards, cross-server payments, mail, cosmetics and auction escrow passed');
  } finally {
    sender?.end();
    receiver?.end();
    proxy.kill();
  }
}
run().catch(error=>{console.error(error);process.exitCode=1;});
