import {
  roots,
  commands,
  providers,
  listeners,
  pathKey,
  rootNodes,
  command,
  on,
  defineAddon,
} from "./registry.js";
import { lang, mm, registerLang, translations } from "./language.js";
import { feedback } from "./feedback.js";
import {
  addonConfig,
  Addon,
  Command,
  Arg,
  Run,
  EventHandler,
  Listener,
  Events,
} from "./decorators.js";
import { adventure } from "./adventure.js";
import { item, menuEvent } from "./gui.js";
import { Model, Id, Field, Index, Unique } from "./models.js";
import { ref, Ref } from "./relations.js";

export {
  command,
  on,
  defineAddon,
  mm,
  lang,
  registerLang,
  Command,
  Arg,
  Run,
  Listener,
  EventHandler,
  Events,
  Addon,
  adventure,
  item,
  Model,
  Id,
  Field,
  Index,
  Unique,
  Ref,
  ref,
};

export const harness = Object.freeze({
  command,
  on,
  defineAddon,
  mm,
  lang,
  registerLang,
  Command,
  Arg,
  Run,
  Listener,
  EventHandler,
  Events,
  Addon,
  adventure,
  item,
  Model,
  Id,
  Field,
  Index,
  Unique,
  Ref,
  ref,
});
Object.defineProperty(globalThis, "harness", { value: harness });

function apply(output, result) {
  if (result === undefined || result === null) return;
  if (Number.isInteger(result)) output.result = result;
  else if (typeof result === "object" && !Array.isArray(result)) Object.assign(output, result);
  else throw new TypeError("Expected an integer result or an output object");
}

export async function initialize(exports, directory) {
  const config = addonConfig(exports.default ?? exports);
  const setup = typeof config === "function" ? config : config.setup;
  if (setup) await setup(harness);
  for (const [event, handler] of Object.entries(config.events ?? {})) on(event, handler);
  for (const [name, handler] of Object.entries(config.commands ?? {}))
    command(name).executes(handler);
  const handle = config.handle ?? exports.handle;
  for (const [locale, entries] of Object.entries(config.lang ?? {})) registerLang(locale, entries);
  const manifest = {
    name: config.name ?? directory,
    version: config.version ?? 1,
    capabilities: config.capabilities ?? ["events"],
    command_tree: roots,
    provides: config.provides ?? {},
    service_consumers: config.serviceConsumers ?? {},
    requires: config.requires ?? {},
    addon_dependencies: config.dependencies ?? {},
    settings: config.settings,
    web: config.web,
    pages: config.pages ?? [],
    lang: translations,
    subscriptions: config.subscriptions ?? [],
    jobs: config.jobs ?? [],
  };
  return {
    manifest,
    dispatch: async (event, read) => {
      const output = {};
      const reply = feedback(output, event, read);
      if (
        event.event === "menu_click" ||
        event.event === "menu_close" ||
        event.event === "disconnect"
      ) {
        await menuEvent(event, reply);
      }
      if (event.event === "resolve") {
        const words = event.argument.replace(/^\//, "").split(/\s+/);
        const root = rootNodes.get(words[0]);
        if (root?.node.redirect) words[0] = root.node.redirect;
        for (const { path, callback } of providers.values()) {
          if (path[0] !== words[0]) continue;
          let node = rootNodes.get(path[0])?.node;
          if (
            node?.permission &&
            !event.permissions.includes("*") &&
            !event.permissions.includes(node.permission)
          )
            continue;
          for (let i = 1; i < path.length; i++) {
            node = node?.children.find((child) => child.name === path[i]);
            if (
              !node ||
              (node.permission &&
                !event.permissions.includes("*") &&
                !event.permissions.includes(node.permission)) ||
              (!node.argument && words[i] !== path[i])
            ) {
              node = undefined;
              break;
            }
          }
          if (!node) continue;
          const values = await callback(event, reply);
          (output.suggestions ??= {})[path.at(-1)] = values.map((value) => {
            if (typeof value === "string") return value;
            (output.tooltips ??= {})[value.value] = value.tooltip;
            return value.value;
          });
        }
      }
      if (event.event === "command") {
        const callback = commands.get(pathKey(event.path));
        if (callback) apply(output, await callback(event, reply));
      }
      for (const listener of listeners.get(event.event) ?? []) {
        apply(output, await listener(event, reply));
      }
      if (handle) apply(output, await handle(event, reply));
      return output;
    },
  };
}
