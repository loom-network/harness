import { existsSync, lstatSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const addonId = /^[a-z0-9_-]{1,64}$/;
const identifier = /^[a-z0-9_.-]{1,64}$/;
const root = fileURLToPath(new URL("..", import.meta.url));
const dashboard = dirname(fileURLToPath(import.meta.url));

type View = {
  id: string;
  title: string;
  permission: string;
  service: string;
  version: number;
  method: string;
  entry: string;
};

function view(value: unknown): value is View {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const item = value as Partial<View>;
  return typeof item.id === "string" && addonId.test(item.id)
    && typeof item.title === "string" && item.title.trim().length > 0 && item.title.length <= 80
    && typeof item.permission === "string" && item.permission.length > 0 && item.permission.length <= 128
    && typeof item.service === "string" && identifier.test(item.service)
    && typeof item.version === "number" && Number.isInteger(item.version) && item.version > 0 && item.version <= 65535
    && typeof item.method === "string" && identifier.test(item.method)
    && typeof item.entry === "string" && !isAbsolute(item.entry) && item.entry.endsWith(".tsx");
}

export function discoverViews() {
  const entries = [];
  const siblings = readdirSync(root, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  for (const sibling of siblings) {
    if (!sibling.isDirectory() || !addonId.test(sibling.name) || join(root, sibling.name) === dashboard) continue;
    const directory = join(root, sibling.name, "dashboard");
    const manifest = join(directory, "pages.json");
    if (!existsSync(manifest)) continue;
    if (lstatSync(directory).isSymbolicLink() || lstatSync(manifest).isSymbolicLink()) {
      throw new Error(`Invalid addon Dashboard path ${manifest}`);
    }
    const views: unknown = JSON.parse(readFileSync(manifest, "utf8"));
    if (!Array.isArray(views) || views.length > 16) throw new Error(`Invalid views in ${manifest}`);
    const ids = new Set<string>();
    for (const item of views) {
      if (!view(item) || ids.has(item.id)) throw new Error(`Invalid or duplicate view in ${manifest}`);
      ids.add(item.id);
      const file = realpathSync(join(directory, item.entry));
      const path = relative(realpathSync(directory), file);
      if (isAbsolute(path) || path === ".." || path.startsWith(".." + sep) || !lstatSync(file).isFile()) {
        throw new Error(`View entry must be a local TSX file in ${directory}`);
      }
      entries.push({ ...item, addon: sibling.name, directory, file });
    }
  }
  return entries;
}
