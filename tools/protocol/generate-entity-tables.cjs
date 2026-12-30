const fs = require("node:fs");
const path = require("node:path");
const { backend, client, version } = require("./protocol-data.cjs");

const renamed = { boat: "oak_boat", chest_boat: "oak_chest_boat", potion: "splash_potion" };
const rows = backend.entitiesArray.flatMap(entity => {
  const target = client.entitiesByName[renamed[entity.name] ?? entity.name];
  if (!entity.metadataKeys || !target?.metadataKeys) return [];
  const indices = entity.metadataKeys.map(key => target.metadataKeys.indexOf(key));
  if (indices.every((index, previous) => index === previous)) return [];
  return [`        ${entity.id} => &[${indices.join(", ")}], // ${entity.name}`];
});
const file = path.resolve(__dirname, "../../crates/protocol/src/translation/metadata_indices.rs");
fs.writeFileSync(file, [
  `// Generated from minecraft-data ${version}. Do not edit by hand.`,
  "// Regenerate with node tools/protocol/generate-entity-tables.cjs.",
  "",
  "#[rustfmt::skip]",
  "pub(super) fn indices(entity_type: usize) -> &'static [i8] {",
  "    match entity_type {",
  ...rows,
  "        _ => &[],",
  "    }",
  "}",
  "",
].join("\n"));
