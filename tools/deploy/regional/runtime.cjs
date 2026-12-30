const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { setTimeout: delay } = require("node:timers/promises");

function launch(exe, args, cwd, env, log) {
  const child = spawn(exe, args, { cwd, env, stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
  const output = fs.createWriteStream(log, { flags: "a" });
  let recent = "";
  function record(chunk) {
    output.write(chunk);
    recent = (recent + chunk.toString()).slice(-8192);
  }
  child.stdout.on("data", record);
  child.stderr.on("data", record);
  child.stdin.on("error", () => {});
  child.on("error", error => record(Buffer.from(`${error.message}\n`)));
  child.once("close", () => output.end());
  const alive = () => !!child.pid && child.exitCode === null && child.signalCode === null;
  return { child, alive, recent: () => recent, log };
}

async function waitFor(label, predicate, process, timeout = 120000) {
  const deadline = Date.now() + timeout;
  do {
    if (!process.alive()) throw new Error(`${label} exited. See ${process.log}\n${process.recent()}`);
    if (await predicate()) return;
    await delay(250);
  } while (Date.now() < deadline);
  throw new Error(`Timed out waiting for ${label}. See ${process.log}`);
}

async function terminate(process, graceful) {
  if (!process?.alive()) return;
  if (graceful) process.child.stdin.write("stop\n");
  else process.child.kill();
  try {
    await once(process.child, "close", { signal: AbortSignal.timeout(40000) });
  } catch (error) {
    if (process.alive()) throw new Error(`The process did not stop. See ${process.log}`, { cause: error });
  }
}

async function loomReady(world) {
  try {
    const response = await fetch(`http://127.0.0.1:${world.control}/health`, {
      method: "POST",
      headers: { Authorization: `Bearer ${world.secret}`, "Content-Type": "application/json" },
      body: "null",
      signal: AbortSignal.timeout(1400),
    });
    return response.ok && (await response.json()).ready === true;
  } catch {
    return false;
  }
}

function runRole(root, settings, site, env, role) {
  const cwd = path.join(root, "proxies", site.name);
  const configs = { coordinator: ["coordinator", "--control-only"], proxy: [], gateway: ["gateway"] };
  return launch(settings.harness, ["harness.toml", ...configs[role]], cwd, env,
    path.join(cwd, "logs", `${role}.log`));
}

module.exports = { launch, loomReady, runRole, terminate, waitFor };
