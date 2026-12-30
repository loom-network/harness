const fs = require("node:fs");
const path = require("node:path");

const [name, dest = "addons"] = process.argv.slice(2);
if (!/^[a-z][a-z0-9_]{0,31}$/.test(name)) {
  throw new Error("Use a lowercase addon name with letters, digits and underscores.");
}
const root = path.resolve(dest, name);
const types = path.resolve(__dirname, "../../sdk/js");
const files = ["harness.d.ts", "ui.d.ts", "decorators.d.ts", "models.d.ts"];
const source = `import { Addon, Command, Run, type CommandCtx } from "harness";

@Command("${name}", { description: "help.welcome" })
class Greeting {
  @Run
  run(ctx: CommandCtx) {
    ctx.notify("success", "welcome", { player: ctx.sender.name });
    return 1;
  }
}

@Addon({ capabilities: ["ui"] })
export default class Welcome {}
`;

fs.mkdirSync(dest, { recursive: true });
fs.mkdirSync(root);
fs.mkdirSync(path.join(root, "src"));
fs.mkdirSync(path.join(root, "types"));
fs.mkdirSync(path.join(root, "lang"));
fs.writeFileSync(
  path.join(root, "lang/en_us.json"),
  JSON.stringify(
    {
      welcome: "<gray>Hello,</gray> <aqua><player></aqua><gray>!</gray>",
      "help.welcome": "Greet the current player.",
    },
    null,
    2,
  ) + "\n",
);
for (const file of files) fs.copyFileSync(path.join(types, file), path.join(root, "types", file));
fs.writeFileSync(path.join(root, "src/index.ts"), source);
fs.writeFileSync(
  path.join(root, "tsconfig.json"),
  JSON.stringify(
    {
      compilerOptions: {
        experimentalDecorators: true,
        target: "ES2022",
        module: "ESNext",
        moduleResolution: "Bundler",
        strict: true,
        noEmit: true,
      },
      include: ["src/**/*.ts", "types/*.d.ts"],
    },
    null,
    2,
  ) + "\n",
);
console.log(root);
