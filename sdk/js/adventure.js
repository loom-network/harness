import { mm } from "./language.js";

export const adventure = Object.freeze({
  miniMessage: mm,
  format(parts, ...values) {
    const placeholders = {};
    let template = parts[0];
    for (const [index, value] of values.entries()) {
      const key = "value_" + index;
      placeholders[key] = String(value);
      template += "<" + key + ">" + parts[index + 1];
    }
    return mm(template, placeholders);
  },
  text: (text, color) => ({ text, color }),
  join: (...extra) => ({ extra }),
  hover: (text, hover) => ({ extra: [text], hover }),
  click: (text, action, value) => ({ extra: [text], click: { action, value } }),
  translate: (translate, ...values) => ({ translate, with: values }),
  keybind: (keybind) => ({ keybind }),
});
