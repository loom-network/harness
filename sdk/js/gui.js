import { contextFor } from "./context.js";

const activeMenus = new Map();

export function item(material) {
  const value = { material };
  return {
    name(text) {
      value.name = text;
      return this;
    },
    lore(...lines) {
      value.lore = lines;
      return this;
    },
    count(count) {
      value.count = count;
      return this;
    },
    glint(enabled = true) {
      value.glint = enabled;
      return this;
    },
    build() {
      return { ...value };
    },
  };
}

export function gui({ id, title, rows }, event, ui) {
  const menu = { id, title, rows, buttons: [] };
  const handlers = new Map();
  return {
    fill(value) {
      menu.filler = value;
      return this;
    },
    border(value) {
      menu.border = value;
      return this;
    },
    slot(slot, value, handler, cooldownMs = 0) {
      const action = handler ? "slot:" + slot : "";
      menu.buttons.push({ slot, item: value, action, disabled: !handler, cooldown_ms: cooldownMs });
      if (handler) handlers.set(action, handler);
      return this;
    },
    back(handler) {
      menu.back = "back";
      handlers.set("back", handler);
      return this;
    },
    open() {
      if (activeMenus.size >= 4096 && !activeMenus.has(event.session)) {
        throw new Error("Too many active menus");
      }
      activeMenus.set(event.session, { id, handlers });
      ui.menu(menu);
    },
  };
}

export async function menuEvent(event, ui) {
  const current = activeMenus.get(event.session);
  if (!current) return;
  if (event.event === "disconnect") {
    activeMenus.delete(event.session);
    return;
  }
  if (event.interaction?.menu !== current.id) return;
  if (event.event === "menu_close") {
    activeMenus.delete(event.session);
    return;
  }
  const handler = current.handlers.get(event.interaction.action);
  if (handler) await handler(contextFor(event, ui));
}
