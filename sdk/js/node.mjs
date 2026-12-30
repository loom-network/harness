import { registerHooks, stripTypeScriptTypes } from "node:module";
import { readFileSync, statSync } from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolve, extname, relative } from "node:path";

const [entry, name] = process.argv.slice(1);
const emit = process.stdout.write.bind(process.stdout);
process.stdout.write = process.stderr.write.bind(process.stderr);
const send = (value) => emit(JSON.stringify(value) + "\n");
const api = "harness:harness.js";
const stdin = createInterface({ input: process.stdin, crlfDelay: Infinity });
const lines = stdin[Symbol.asyncIterator]();
const [sdk, modules] = JSON.parse((await lines.next()).value);
const isFile = (path) => statSync(path, { throwIfNoEntry: false })?.isFile();

registerHooks({
  resolve(specifier, context, next) {
    if (context.parentURL?.startsWith("harness:") && specifier.startsWith("./")) {
      const key = specifier.slice(2);
      if (Object.hasOwn(sdk, key)) return { url: "harness:" + key, shortCircuit: true };
    }
    if (specifier === "harness") {
      if (context.conditions.includes("require")) {
        return { url: "harness:cjs", shortCircuit: true };
      }
      return { url: api, shortCircuit: true };
    }
    try {
      return next(specifier, context);
    } catch (error) {
      if (
        !["ERR_MODULE_NOT_FOUND", "ERR_UNSUPPORTED_DIR_IMPORT"].includes(error.code) ||
        !context.parentURL?.startsWith("file:") ||
        (!specifier.startsWith("./") && !specifier.startsWith("../"))
      )
        throw error;
      const base = fileURLToPath(new URL(specifier, context.parentURL));
      const candidates =
        extname(base) === ".js"
          ? [base.slice(0, -3) + ".ts"]
          : [base + ".ts", base + ".js", resolve(base, "index.ts"), resolve(base, "index.js")];
      const path = candidates.find(isFile);
      if (!path) throw error;
      return next(pathToFileURL(path).href, context);
    }
  },
  load(url, context, next) {
    if (url.startsWith("harness:") && Object.hasOwn(sdk, url.slice(8))) {
      return { format: "module", source: sdk[url.slice(8)], shortCircuit: true };
    }
    if (url === "harness:cjs") {
      return {
        format: "commonjs",
        source: "module.exports = globalThis.harness;",
        shortCircuit: true,
      };
    }
    if (url.startsWith("file:") && !url.includes("/node_modules/")) {
      const file = fileURLToPath(url);
      const key = relative(process.cwd(), file).replaceAll("\\", "/");
      if (Object.hasOwn(modules, key)) {
        return { format: "module", source: modules[key], shortCircuit: true };
      }
      if (!url.endsWith(".ts")) return next(url, context);
      const source = stripTypeScriptTypes(readFileSync(file, "utf8"), {
        mode: "transform",
        sourceMap: true,
        sourceUrl: url,
      });
      return { format: "module", source, shortCircuit: true };
    }
    return next(url, context);
  },
});

try {
  const { initialize } = await import(api);
  const exports = await import(pathToFileURL(resolve(entry)).href);
  const addon = await initialize(exports, name);
  send({ version: 1, manifest: addon.manifest });
  const read = async (request) => {
    send({ query: request });
    const response = JSON.parse((await lines.next()).value);
    if (response.error) throw new Error(response.error);
    return response.data;
  };
  for await (const line of lines) {
    let tail = Promise.resolve();
    try {
      const query = (request) => {
        const result = tail.then(() => read(request));
        tail = result.catch(() => {});
        return result;
      };
      const output = await addon.dispatch(JSON.parse(line), query);
      await tail;
      send(output);
    } catch (error) {
      await tail;
      send({ error: String(error.stack ?? error).slice(0, 2048) });
    }
  }
} catch (error) {
  console.error(error);
  process.exitCode = 1;
}
