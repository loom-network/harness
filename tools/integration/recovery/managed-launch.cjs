const fs = require("node:fs");
const path = require("node:path");
const { start, stop } = require("../fixture.cjs");

async function main() {
  const [id, launcher] = process.argv.slice(2);
  const server = { id, launcher, dir: process.cwd() };
  const marker = path.join(server.dir, "fixture-launches");
  const cleanup = path.join(server.dir, "fixture-stop");
  if (fs.existsSync(cleanup)) return;
  start(server);
  fs.appendFileSync(marker, `${server.child.pid}\n`);
  const interval = setInterval(() => {
    if (!fs.existsSync(cleanup)) return;
    clearInterval(interval);
    stop(server).catch((error) => {
      console.error(error);
      process.exitCode = 1;
    });
  }, 100);
  server.child.once("exit", (code) => {
    clearInterval(interval);
    fs.writeFileSync(path.join(server.dir, "fixture-exit"), String(code));
    process.exitCode = code ?? 1;
  });
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
