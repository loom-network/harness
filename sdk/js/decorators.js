import { command, sharedCommand, on } from "./registry.js";
import { contextFor } from "./context.js";

const declared = new WeakMap();
const addonOptions = new WeakMap();

// OXC lowers legacy JS and TS decorators to this hook in both runtimes.
Object.defineProperty(globalThis, "babelHelpers", {
  value: Object.freeze({
    decorate(decorators, target, name, descriptor) {
      if (name === undefined) {
        for (const decorate of decorators.reverse()) target = decorate(target) ?? target;
        return target;
      }
      const method = descriptor === null;
      if (method) descriptor = Object.getOwnPropertyDescriptor(target, name);
      for (const decorate of decorators.reverse()) {
        descriptor = decorate(target, name, descriptor) ?? descriptor;
      }
      if (method && descriptor) Object.defineProperty(target, name, descriptor);
      return descriptor;
    },
  }),
});
const listenersByClass = new WeakMap();

function declaration(target) {
  if (!declared.has(target)) declared.set(target, { args: [] });
  return declared.get(target);
}

export function Arg(name, options = {}) {
  return (target, field) => {
    const args = declaration(target).args;
    if (args.some((arg) => arg.name === name || arg.field === field)) {
      throw new TypeError("Duplicate command argument " + name);
    }
    args.push({ ...options, name, field });
  };
}

export function Run(target, method) {
  const command = declaration(target);
  if (command.method !== undefined) throw new TypeError("Only one @Run is allowed");
  command.method = method;
}

export function Command(path, options = {}) {
  return (Type) => {
    const { args, method } = declaration(Type.prototype);
    if (method === undefined) throw new TypeError("Missing @Run for " + path);
    const names = path.trim().split(/\s+/);
    let node = sharedCommand(names[0]);
    for (const name of names.slice(1)) node = node.sharedLiteral(name);
    if (options.permission) node.requires(options.permission);
    if (options.description) node.describe(options.description);
    const execute = async (event, ui) => {
      const instance = new Type();
      const ctx = contextFor(event, ui);
      for (const arg of args) {
        const value = ctx.args[arg.name];
        if (value === undefined) continue;
        if (arg.type === "player" || arg.type === "players") {
          const lookup = (id) =>
            event.network?.players.find((player) => player.id === id) ?? { id };
          ctx.args[arg.name] = Array.isArray(value) ? value.map(lookup) : lookup(value);
        }
        instance[arg.field] = ctx.args[arg.name];
      }
      const result = await instance[method](ctx);
      return result === undefined ? 1 : result;
    };
    let optional = false;
    for (const arg of args) {
      if (arg.optional) {
        optional = true;
        node.executes(execute);
      } else if (optional) {
        throw new TypeError("Required arguments must precede optional arguments");
      }
      const { name, type = "word", min, max, values, greedy, suggest } = arg;
      const parser = greedy ? "greedy" : type === "int" ? "integer" : type;
      node = node.argument(name, parser, { min, max, values });
      if (suggest)
        node.suggests((event, ui) => {
          const partial = event.argument.split(/\s/).at(-1);
          return suggest(partial, contextFor(event, ui));
        });
    }
    node.executes(execute);
    for (const alias of options.aliases ?? []) {
      if (names.length !== 1) throw new TypeError("Aliases require a root command");
      command(alias).redirect(names[0]);
    }
  };
}

export function EventHandler(event, filter) {
  return (target, method) => {
    if (!listenersByClass.has(target)) listenersByClass.set(target, []);
    listenersByClass.get(target).push({ event, method, filter });
  };
}

export function Listener(Type) {
  const instance = new Type();
  const handlers = listenersByClass.get(Type.prototype);
  if (!handlers?.length) throw new TypeError("Missing @EventHandler");
  for (const { event, method, filter } of handlers) {
    on(event, (input, ui) => {
      if (filter !== undefined && input.argument !== filter) return;
      return instance[method](contextFor(input, ui));
    });
  }
}

export function Addon(options) {
  return (Type) => {
    addonOptions.set(Type, options);
  };
}

export function addonConfig(value) {
  if (!addonOptions.has(value)) return value;
  const instance = new value();
  return {
    ...addonOptions.get(value),
    setup: (api) => instance.setup?.(api),
    handle: instance.handle?.bind(instance),
  };
}

export const Events = Object.freeze({
  Login: "login",
  Joined: "joined",
  Command: "command",
  Resolve: "resolve",
  Switch: "switch",
  Switched: "switched",
  Tick: "tick",
  TransferReady: "transfer_ready",
  TransferCancelled: "transfer_cancelled",
  Delivered: "delivered",
  Disconnect: "disconnect",
  MenuClick: "menu_click",
  MenuClose: "menu_close",
  FormSubmit: "form_submit",
  FormCancel: "form_cancel",
  PackStatus: "pack_status",
  BroadcastReceipt: "broadcast_receipt",
  Timer: "timer",
  Service: "service",
  ServiceReply: "service_reply",
  PermissionsChanged: "permissions_changed",
  DisplayClick: "display_click",
  WorldResult: "world_result",
  HttpResult: "http_result",
  Chat: "chat",
  CommandInput: "command_input",
  Kick: "kick",
  TransferFailed: "transfer_failed",
  ServerChanged: "server_changed",
  Channel: "channel",
  Presence: "presence",
  ServerTimer: "server_timer",
  WebRequest: "web_request",
  WebPage: "web_page",
  WebResult: "web_result",
  CommandDenied: "command_denied",
});
