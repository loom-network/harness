import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { normalizePath, type Plugin } from "vite";
import { discoverViews } from "../views";

const registry = "virtual:dashboard-addon-views";
const prefix = "virtual:dashboard-addon-view/";

export function addonViews(): Plugin {
  const views = discoverViews();
  const entries = new Map(views.map(({ addon, id, file }) => [`${addon}/${id}`, normalizePath(file)]));
  const roots = [...new Set(views.map(({ directory }) => directory))];
  const web = fileURLToPath(new URL(".", import.meta.url));
  const css = normalizePath(fileURLToPath(new URL("./src/styles.css", import.meta.url)));
  return {
    name: "dashboard-addon-views",
    enforce: "pre",
    config() {
      return { server: { fs: { allow: [web, ...roots] } } };
    },
    resolveId(source) {
      if (source === registry) return "\0" + registry;
      if (source.startsWith(prefix)) return entries.get(source.slice(prefix.length));
    },
    load(id) {
      if (id !== "\0" + registry) return;
      const modules = [...entries.keys()].map((key) =>
        `${JSON.stringify(key)}: () => import(${JSON.stringify(prefix + key)})`);
      return `export default { ${modules.join(",\n")} };`;
    },
    transform(code, id) {
      if (normalizePath(id) !== css || roots.length === 0) return;
      const sources = roots.map((root) => {
        const path = normalizePath(relative(dirname(css), root));
        return `@source ${JSON.stringify(path)};`;
      });
      return `${code}\n${sources.join("\n")}\n`;
    },
  };
}
