export const translations = Object.create(null);

export function mm(mini, placeholders = {}) {
  return { mini, placeholders };
}

export function registerLang(locale, entries) {
  const name = locale.toLowerCase().replaceAll("-", "_");
  translations[name] = { ...translations[name], ...entries };
}

export function lang(event, key, values = {}) {
  const template = event.lang?.[key];
  if (template === undefined) return key;
  return mm(
    template,
    Object.fromEntries(Object.entries(values).map(([name, value]) => [name, String(value)])),
  );
}
