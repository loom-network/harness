import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL(".", import.meta.url));
const read = (name) => readFileSync(join(root, name), "utf8");
const pkg = JSON.parse(read("package.json"));
const registered = { ...pkg.dependencies, ...pkg.devDependencies };

function requireStack(condition, reason) {
  if (!condition) throw new Error("Dashboard stack: " + reason);
}

export function verifyStack() {
  const requirements = {
    tailwindcss: 4, "@tailwindcss/vite": 4, "@tanstack/react-query": 5,
    "@tanstack/react-router": 1, "@tanstack/router-plugin": 1, "@tanstack/react-table": 8,
    zod: 4, react: 19, vite: 8, "radix-ui": 1, "class-variance-authority": 0,
    "tailwind-merge": 3,
  };
  for (const [name, major] of Object.entries(requirements)) {
    requireStack(registered[name]?.startsWith(major + "."), name + " must be pinned to major " + major);
  }
  requireStack(!registered.next && !registered["react-router-dom"], "Use TanStack file routes");
  requireStack(read("bun.lock").includes('"@tanstack/router-plugin"'), "Commit the Bun lockfile");
  requireStack(read("vite.config.ts").includes("tanstackRouter("), "Enable the file router plugin");
  requireStack(read("vite.config.ts").includes("tailwindcss("), "Enable Tailwind in Vite");
  requireStack(read("src/styles.css").includes('@import "tailwindcss"') && read("src/styles.css").includes("@theme"), "Use Tailwind v4 theme tokens");
  requireStack(read("src/main.tsx").includes("QueryClientProvider"), "Use TanStack Query");
  requireStack(read("src/contract.ts").includes('from "zod"'), "Validate browser API contracts with Zod");
  requireStack(read("src/components/roster.tsx").includes("useReactTable("), "Use TanStack Table for rosters");
  requireStack(read("src/components/ui/button.tsx").includes("cva(") && read("src/components/ui/dialog.tsx").includes("radix-ui"), "Keep ShadCN primitives");
  requireStack(JSON.parse(read("components.json")).aliases.ui === "@/components/ui", "Keep ShadCN configured");
  const routes = readdirSync(join(root, "src/routes")).filter((name) => name.endsWith(".tsx"));
  requireStack(routes.includes("__root.tsx") && routes.includes("index.tsx"), "Require file routes");
  for (const route of routes) {
    requireStack(read("src/routes/" + route).includes(route === "__root.tsx" ? "createRootRoute(" : "createFileRoute("), route + " must use TanStack Router");
  }
  const components = readdirSync(join(root, "src/components")).filter((name) => name.endsWith(".tsx"));
  for (const name of components) {
    const component = read("src/components/" + name);
    requireStack(!component.includes(".css") && !component.includes("styled-components"), name + " must use Tailwind utilities");
  }
}

verifyStack();
