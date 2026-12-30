import { contextFor } from "./context.js";

export const roots = [];
export const commands = new Map();
export const providers = new Map();
export const listeners = new Map();
export const pathKey = (path) => path.join(" ");

export function defineAddon(options) {
  return options;
}

export function on(event, callback) {
  if (typeof callback !== "function") throw new TypeError("Expected an event handler");
  if (!listeners.has(event)) listeners.set(event, []);
  listeners.get(event).push(callback);
}

class Node {
  constructor(parent, path, name, argument) {
    this.children = new Map();
    this.path = [...path, name];
    this.node = { name, children: [] };
    if (argument) this.node.argument = argument;
    parent.push(this.node);
  }

  literal(name) {
    const child = new Node(this.node.children, this.path, name);
    this.children.set(name, child);
    return child;
  }

  sharedLiteral(name) {
    return this.children.get(name) ?? this.literal(name);
  }

  argument(name, type, options = {}) {
    return new Node(this.node.children, this.path, name, { type, ...options });
  }

  describe(key) {
    this.node.description = key;
    return this;
  }

  requires(permission) {
    this.node.permission = permission;
    return this;
  }

  run(handler) {
    return this.executes((event, ui) => handler(contextFor(event, ui)));
  }

  executes(callback) {
    if (typeof callback !== "function") throw new TypeError("Expected a command handler");
    if (this.node.executable) throw new TypeError("Duplicate command " + pathKey(this.path));
    this.node.executable = true;
    commands.set(pathKey(this.path), callback);
    return this;
  }

  suggests(callback) {
    if (!this.node.argument) throw new TypeError("Suggestions require an argument");
    this.node.suggest = true;
    providers.set(pathKey(this.path), { path: this.path, callback });
    return this;
  }

  redirect(name) {
    this.node.redirect = name;
    return this;
  }

  fork(name) {
    this.node.fork = true;
    return this.redirect(name);
  }
}

export const rootNodes = new Map();
export function command(name) {
  const node = new Node(roots, [], name);
  rootNodes.set(name, node);
  return node;
}

export function sharedCommand(name) {
  return rootNodes.get(name) ?? command(name);
}
