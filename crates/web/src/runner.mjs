import { createServer } from "node:http";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { once } from "node:events";

const [action, framework, entry, output] = process.argv.slice(1);
// Forked framework workers must run their own scripts instead of inheriting this eval.
process.execArgv = [];
const root = process.cwd();
const port = Number(process.env.HARNESS_WEB_PORT);
const require = createRequire(resolve(root, "package.json"));
const load = (name) => import(pathToFileURL(require.resolve(name)).href);
const development = action === "dev";
const options = { root, port, development, output, addon: process.env.HARNESS_WEB_ADDON };

async function build() {
  if (framework === "vite") {
    const vite = await load("vite");
    await vite.build({ root, build: { outDir: output } });
  } else if (framework === "next") {
    process.argv = [process.execPath, require.resolve("next/dist/bin/next"), "build", root];
    require("next/dist/bin/next");
  } else {
    const app = await import(pathToFileURL(entry).href);
    await app.build(options);
  }
}

async function serve() {
  process.stdin.resume();
  process.stdin.on("end", () => process.exit(0));
  const server = createServer();
  if (framework === "vite") {
    const vite = await load("vite");
    const socket = { server, clientPort: port };
    const app = await vite.createServer({
      root,
      server: {
        host: "127.0.0.1",
        middlewareMode: true,
        ...(Number.parseInt(vite.version) >= 8 ? { ws: socket } : { hmr: socket }),
        fs: { strict: true, allow: [root] },
      },
    });
    server.on("request", app.middlewares);
  } else if (framework === "next") {
    const next = require("next");
    const app = next({
      dir: root,
      dev: development,
      hostname: "127.0.0.1",
      port,
      httpServer: server,
    });
    await app.prepare();
    server.on("request", app.getRequestHandler());
  } else {
    const app = await import(pathToFileURL(entry).href);
    await app[action]({ ...options, server });
  }
  if (!server.listenerCount("request")) throw new Error("Web entry must attach a request handler");
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  console.log("HARNESS_WEB_READY " + server.address().port);
}

if (action === "build") await build();
else await serve();
