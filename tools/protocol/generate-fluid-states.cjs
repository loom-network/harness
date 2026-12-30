const fs = require("node:fs");
const path = require("node:path");
const { digit, layout } = require("./block-state-rules.cjs");
const { backend } = require("./protocol-data.cjs");

const fluidBlocks = new Set(["water", "lava", "bubble_column", "kelp", "kelp_plant", "seagrass", "tall_seagrass"]);
const blocks = backend.blocksArray;
const maxState = Math.max(...blocks.map(block => block.maxStateId));
const occupied = Buffer.alloc(Math.ceil((maxState + 1) / 8));
for (const block of blocks) {
  const fluid = fluidBlocks.has(block.name);
  const waterlogged = layout(block).get("waterlogged");
  if (!fluid && !waterlogged) continue;
  for (let id = block.minStateId; id <= block.maxStateId; id++) {
    if (fluid || waterlogged.values[digit(id - block.minStateId, waterlogged)] === "true") {
      occupied[id >> 3] |= 1 << (id & 7);
    }
  }
}
const output = path.resolve(__dirname, "../../crates/protocol/registries/767");
fs.mkdirSync(output, { recursive: true });
fs.writeFileSync(path.join(output, "fluid-states.bin"), occupied);
