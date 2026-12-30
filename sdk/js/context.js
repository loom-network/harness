import { lang } from "./language.js";
import { adventure } from "./adventure.js";
import { gui } from "./gui.js";

function storeFor(event, ui, scope) {
  const prefix = scope === "network" ? "network/" : `${scope}/${event[scope]}/`;
  const get = (key, fallback) => {
    const value = ui.get(scope, key);
    return value === undefined ? fallback : value;
  };
  const change = (type, key, fields = {}) => ui.transaction({ scope, type, key, ...fields });
  return {
    get,
    keys(start = "") {
      return Object.keys(event.store ?? {})
        .filter((key) => key.startsWith(prefix + start))
        .map((key) => key.slice(prefix.length));
    },
    set(key, value, ttl) {
      change("set", key, { value, ttl });
    },
    delete(key) {
      change("delete", key);
    },
    increment(key, delta = 1, bounds = {}) {
      change("increment", key, { delta, ...bounds });
    },
    check(key, expected) {
      change("check", key, { expected });
    },
  };
}

export function contextFor(event, ui) {
  const args = event.arguments ?? {};
  const player = {
    id: event.player,
    name: event.name,
    server: event.server,
    locale: event.locale,
    hasPermission: (name) => event.permissions.includes("*") || event.permissions.includes(name),
    sendMessage: (text) => ui.chat(text),
    actionBar: (text) => ui.actionBar(text),
    title: (title, subtitle, timing) => ui.title(title, subtitle, timing),
    playSound: (name, options) => ui.sound(name, options),
    transfer: (server) => ui.route(server),
  };
  return {
    ...event,
    args,
    arguments: args,
    sender: player,
    ui,
    adventure,
    lang: (key, values) => lang(event, key, values),
    notify: (tone, key, values) => ui.notify(tone, key, values),
    strings: event.lang,
    store: (scope) => storeFor(event, ui, scope),
    db: (type) => ui.db(type),
    playerValue: (id, key) => event.store?.[`player/${id}/${key}`]?.value,
    gui: (options) => gui(options, event, ui),
    http: {
      get: (endpoint, id = endpoint) => ui.http(id, endpoint),
      post: (endpoint, body, id = endpoint) => ui.http(id, endpoint, body),
    },
    services: {
      call: (service, version, method, data, id = method) =>
        ui.call(service, version, method, data, id),
      reply: (value) => ui.reply(value),
    },
    publish: (topic, data, recipient) => ui.publish(topic, data, recipient),
  };
}
