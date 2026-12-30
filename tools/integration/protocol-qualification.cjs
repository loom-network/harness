const { spawn } = require("node:child_process");
const { once } = require("node:events");
const path = require("node:path");

async function run() {
  const suites = [
    ["World entry, commands, switches, menus and dialogs", "protocol-bridge.cjs"],
    ["Backend inventory, crafting, creative mode and chat", "protocol-inventory.cjs"],
  ];
  const results = [];
  for (const [label, file] of suites) {
    const child = spawn(process.execPath, [path.join(__dirname, file)], { stdio: "inherit" });
    const [code, signal] = await once(child, "exit");
    results.push({ label, passed: code === 0, result: signal ?? code });
  }
  for (const { label, passed, result } of results) {
    console.log(`${passed ? "PASS" : "FAIL"} ${label}${passed ? "" : ` (${result})`}`);
  }
  console.log("Live Mojang login and vanilla-only protocol checks use protocol-vanilla.cjs.");
  if (results.some(result => !result.passed)) process.exitCode = 1;
}

run().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
