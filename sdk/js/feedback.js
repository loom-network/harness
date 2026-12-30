import { lang } from "./language.js";
import { repository } from "./models.js";

export function feedback(output, event, read) {
  const effect = (value) => {
    (output.effects ??= []).push(value);
  };
  return {
    db: (type) => repository(type, output, read),
    lang(key, values) {
      return lang(event, key, values);
    },
    notify(level, key, values) {
      output.notice = lang(event, key, values);
      output.tone = level;
    },
    respond(value) {
      output.reply = value;
    },
    notice(text) {
      output.notice = text;
    },
    message(text) {
      (output.messages ??= []).push(text);
    },
    route(server) {
      output.route = server;
    },
    deny(reason) {
      output.deny = reason;
    },
    state(value) {
      output.state = value;
    },
    get(scope, key) {
      const prefix = scope === "network" ? scope : scope + "/" + event[scope];
      return event.store?.[prefix + "/" + key]?.value;
    },
    transaction(...mutations) {
      (output.mutations ??= []).push(...mutations);
    },
    effect,
    publish(topic, data, recipient) {
      (output.publish ??= []).push({ topic, data, recipient });
    },
    http(id, endpoint, body) {
      (output.http ??= []).push({ id, endpoint, body });
    },
    world(id, operation) {
      (output.world ??= []).push({ id, operation });
    },
    display(display) {
      effect({ type: "display", display });
    },
    hideDisplay(id) {
      effect({ type: "hide_display", id });
    },
    sidebar(title, lines) {
      effect({ type: "sidebar", title, lines });
    },
    clearSidebar() {
      effect({ type: "clear_sidebar" });
    },
    schedule(id, delay_ms, data, repeat_ms) {
      (output.timers ??= []).push({ id, delay_ms, data, repeat_ms });
    },
    cancelTimer(id) {
      (output.timers ??= []).push({ id });
    },
    call(service, version, method, data, id) {
      (output.calls ??= []).push({ service, version, method, data, id });
    },
    reply(data) {
      output.reply = data;
    },
    broadcast(audience, effect, receipt) {
      (output.broadcasts ??= []).push({ audience, effect, receipt });
    },
    map(image) {
      effect({ type: "map", image });
    },
    pack(pack) {
      effect({ type: "pack", pack });
    },
    removePack(id) {
      effect({ type: "remove_pack", id });
    },
    menu(menu) {
      effect({ type: "menu", menu });
    },
    form(form) {
      effect({ type: "form", form });
    },
    cancelForm() {
      effect({ type: "cancel_form" });
    },
    close() {
      effect({ type: "close" });
    },
    chat(text) {
      effect({ type: "chat", text });
    },
    actionBar(text) {
      effect({ type: "action_bar", text });
    },
    title(title, subtitle = "", timing = {}) {
      effect({ type: "title", title, subtitle, ...timing });
    },
    tab(header, footer) {
      effect({ type: "tab", header, footer });
    },
    sound(name, options = {}) {
      effect({ type: "sound", name, ...options });
    },
    bossBar(id, title, progress, options = {}) {
      effect({ type: "boss_bar", id, title, progress, ...options });
    },
    removeBossBar(id) {
      effect({ type: "remove_boss_bar", id });
    },
  };
}
