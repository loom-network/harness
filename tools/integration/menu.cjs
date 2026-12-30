const assert = require('node:assert/strict');
const data = require('../../../loom/tools/stress/build/node_modules/minecraft-data')('1.21.1');

function click(client, window, slot, mode=0, mouseButton=0) {
  client.write('window_click', {
    windowId: window.windowId, stateId: window.stateId, slot, mouseButton, mode,
    changedSlots: [{location: slot, item: {itemCount: 0}}],
    cursorItem: {itemCount: 0},
  });
}

async function update(client, grid, slot, expected) {
  const changed = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('Missing in-place menu update for ' + expected)), 9000);
    function receive(packet) {
      if (packet.windowId !== grid.windowId || packet.slot !== 11 ||
          packet.item.itemId !== data.itemsByName[expected].id) return;
      clearTimeout(timer);
      client.off('set_slot', receive);
      resolve(packet);
    }
    client.on('set_slot', receive);
  });
  click(client, grid, slot);
  const result = await changed;
  assert.notEqual(result.stateId, grid.stateId);
  return result;
}

module.exports = {click, update};
