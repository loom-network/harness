const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { randomBytes } = require("node:crypto");
const { createRequire } = require("node:module");
const { setTimeout: delay } = require("node:timers/promises");

const workspace = path.resolve("build/web-tests");
const requireWeb = createRequire(path.join(workspace, "package.json"));
const WebSocket = requireWeb("ws");
const directory = fs.mkdtempSync(path.join(workspace, "run-"));
const config = path.join(directory, "harness.toml");
const token = randomBytes(32).toString("hex");
const vite = "http://127.0.0.1:25641";
const next = "http://127.0.0.1:25642";
const custom = "http://127.0.0.1:25643";
const admin = "http://127.0.0.1:25644";
const host = "http://127.0.0.1:25645";
const withNext = !process.argv.includes("--no-next");

function write(relative, data) {
  const file = path.join(directory, relative);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, data);
}

function settings(development, extras = "") {
  write(
    "harness.toml",
    `listen = "127.0.0.1:0"
admin_listen = "${admin.slice(7)}"
lobby = "hub"
[servers.hub]
address = "127.0.0.1:25601"
control = "127.0.0.1:25611"
secret = "12345678901234567890123456789012"
[web]
development = ${development}
[web.apps.gallery]
port = 25641
${withNext ? "[web.apps.pages]\nport = 25642" : ""}
[web.apps.custom]
port = 25643
[web.apps.files]
port = 25645
${extras}`,
  );
}

function projects() {
  write(
    "addons/gallery/src/index.ts",
    `import { Addon } from "harness";
@Addon({ web: { framework: "vite", spa: true } })
export default class Gallery {}`,
  );
  write(
    "addons/gallery/web/index.html",
    '<main></main><script type="module" src="/src.js"></script>',
  );
  write(
    "addons/gallery/web/src.js",
    'import "./style.css"; document.querySelector("main").textContent = "hello";',
  );
  write("addons/gallery/web/style.css", "main { color: red; }");
  write("addons/gallery/web/vite.config.mjs", "export default { build: { minify: false } };");
  write("addons/files/index.js", 'export default { web: { framework: "static" } };');
  write("addons/files/web/public/index.html", "Static site");
  write("addons/files/web/public/a b.txt", "Encoded name");
  write(
    "addons/custom/index.js",
    'export default { web: { framework: "custom", entry: "entry.mjs" } };',
  );
  write(
    "addons/custom/web/entry.mjs",
    `
import { writeFileSync, readFileSync } from "node:fs";
export function build() { writeFileSync("compiled", "production"); }
export function start({server}) { attach(server, readFileSync("compiled", "utf8")); }
export function dev({server}) { attach(server, "development"); }
function attach(server, mode) {
  server.on("request", async (req,res) => {
    res.writeHead(200, {"set-cookie": ["alpha=1", "beta=2"]});
    res.write(mode + ":" + req.url + ":");
    for await (const chunk of req) res.write(chunk);
    res.end();
  });
}`,
  );
  if (!withNext) return;
  write("addons/pages/index.js", 'export default { web: { framework: "next" } };');
  write("addons/pages/web/package.json", '{"name":"pages","private":true}');
  write("addons/pages/web/next.config.mjs", "export default { experimental: { cpus: 2 } };");
  write(
    "addons/pages/web/app/layout.jsx",
    "export default function Layout({children}) { return <html><body>{children}</body></html>; }",
  );
  write(
    "addons/pages/web/app/page.jsx",
    `export const dynamic = "force-dynamic";
export default async function Page({searchParams}) { return <h1>{(await searchParams).name}</h1>; }`,
  );
}

async function reload() {
  const response = await fetch(admin + "/reload", {
    method: "POST",
    headers: { authorization: "Bearer " + token },
    signal: AbortSignal.timeout(330000),
  });
  return response.status;
}

async function hotReload() {
  assert.match(await (await fetch(vite)).text(), /@vite\/client/);
  await fetch(vite + "/src.js");
  await fetch(vite + "/style.css");
  const client = await (await fetch(vite + "/@vite/client")).text();
  const key = client.match(/(?:const|let) wsToken = "([^"]+)"/)?.[1];
  assert.ok(key, "Vite client must supply the socket token");
  const socket = new WebSocket(vite.replace("http", "ws") + "/?token=" + key, "vite-hmr");
  try {
    await once(socket, "open", { signal: AbortSignal.timeout(10000) });
    const update = new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("No CSS update")), 12000);
      socket.on("message", (data) => {
        const packet = JSON.parse(data);
        if (packet.type !== "update") return;
        clearTimeout(timer);
        resolve(packet.updates);
      });
    });
    write("addons/gallery/web/style.css", "main { color: blue; }");
    assert.ok((await update).some((change) => change.path.includes("style.css")));
    console.log("Vite HMR passed");
  } finally {
    socket.terminate();
  }
}

async function check(mode) {
  const response = await fetch(custom + "/echo?x=1", { method: "POST", body: "payload" });
  assert.equal(await response.text(), mode + ":/echo?x=1:payload");
  assert.deepEqual(response.headers.getSetCookie(), ["alpha=1", "beta=2"]);
  assert.equal(await (await fetch(host + "/a%20b.txt")).text(), "Encoded name");
  assert.equal((await fetch(host + "/missing")).status, 404);
  assert.equal((await fetch(host + "/%2e%2e%2findex.html")).status, 400);
  if (withNext) {
    for (const name of ["Ethan", "Second"]) {
      const result = await fetch(next + "/?name=" + name, { signal: AbortSignal.timeout(90000) });
      assert.equal(result.status, 200);
      assert.match(await result.text(), new RegExp("<h1>" + name + "</h1>"));
    }
    console.log("Next.js SSR passed in " + mode);
    if (mode === "development") {
      const socket = new WebSocket(next.replace("http", "ws") + "/_next/hmr?id=1");
      try {
        await once(socket, "open", { signal: AbortSignal.timeout(10000) });
        const message = await once(socket, "message", { signal: AbortSignal.timeout(10000) });
        assert.ok(message[0].length);
        console.log("Next.js HMR connection passed");
      } finally {
        socket.terminate();
      }
    }
  }
}

async function run() {
  projects();
  settings(true);
  const proxy = spawn(process.env.HARNESS_TEST_EXE ?? "target/debug/harness.exe", [config], {
    env: { ...process.env, HARNESS_ADMIN_TOKEN: token },
    stdio: ["pipe", "inherit", "pipe"],
  });
  let log = "";
  proxy.stderr.on("data", (data) => {
    log += data;
    process.stderr.write(data);
  });
  try {
    const deadline = Date.now() + 120000;
    while (!log.includes("Harness listening")) {
      assert.equal(proxy.exitCode, null, "Harness failed to start");
      assert.ok(Date.now() < deadline, "Web server startup timed out");
      await delay(100);
    }
    await hotReload();
    await check("development");
    settings(false);
    assert.equal(await reload(), 200);
    await check("production");
    const html = await (
      await fetch(vite + "/account", { headers: { accept: "text/html" } })
    ).text();
    assert.doesNotMatch(html, /@vite\/client/);
    const asset = html.match(/src="([^"]+\.js)"/)[1];
    assert.match(await (await fetch(vite + asset)).text(), /hello/);
    assert.equal((await fetch(vite + "/src.js")).status, 404);
    assert.equal((await fetch(vite, { method: "HEAD" })).status, 200);
    console.log("Static build and SPA routing passed");
    write("addons/gallery/web/src.js", "syntax error = ");
    assert.equal(await reload(), 400);
    assert.match(await (await fetch(vite + asset)).text(), /hello/);
    settings(false, "\n[web.apps.missing]\nport = 25646");
    assert.equal(await reload(), 400);
    console.log("Rejected revision retained the previous site");
    settings(false);
    const revised = fs.readFileSync(config, "utf8")
      .replace("[web.apps.custom]\nport = 25643", "")
      .replace("port = 25641", "port = 25641\ndevelopment = true")
      .replace("[web.apps.pages]\nport = 25642", "");
    write("harness.toml", revised);
    write("addons/gallery/web/src.js", "import './style.css'");
    assert.equal(await reload(), 200);
    assert.match(await (await fetch(vite)).text(), /@vite\/client/);
    assert.equal((await fetch(host)).status, 200);
    await delay(250);
    await assert.rejects(fetch(custom));
    console.log("Per-app development and removal passed");
  } finally {
    if (proxy.exitCode === null) {
      proxy.stdin.end("stop\n");
      await once(proxy, "exit", { signal: AbortSignal.timeout(15000) });
    }
  }
  await delay(300);
  for (const url of [custom, host, vite, ...(withNext ? [next] : [])]) {
    await assert.rejects(fetch(url));
  }
  console.log("Web shutdown passed");
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
