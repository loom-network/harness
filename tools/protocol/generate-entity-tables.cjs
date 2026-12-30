const fs = require("node:fs");
const path = require("node:path");
const { backend, client, releases, schema, version } = require("./protocol-data.cjs");

const renamed = { boat: "oak_boat", chest_boat: "oak_chest_boat", potion: "splash_potion" };
function generate(target, name, visibility) {
  const rows = backend.entitiesArray.flatMap(entity => {
    const next = target.entitiesByName[renamed[entity.name]] ?? target.entitiesByName[entity.name];
    if (!entity.metadataKeys || !next?.metadataKeys) return [];
    const indices = entity.metadataKeys.map(key => next.metadataKeys.indexOf(key));
    if (indices.every((index, previous) => index === previous)) return [];
    return [`        ${entity.id} => &[${indices.join(", ")}], // ${entity.name}`];
  });
  const directory = path.resolve(__dirname, "../../crates/protocol/src/translation");
  fs.writeFileSync(path.join(directory, name), [
    `// Generated from minecraft-data ${version}. Do not edit by hand.`,
    "// Regenerate with node tools/protocol/generate-entity-tables.cjs.",
    "",
    "#[rustfmt::skip]",
    `${visibility} fn indices(entity_type: usize) -> &'static [i8] {`,
    "    match entity_type {",
    ...rows,
    "        _ => &[],",
    "    }",
    "}",
    "",
  ].join("\n"));
}

generate(client, "metadata_indices.rs", "pub(super)");
generate(schema(releases.find(release => release.protocol === 768)),
  "java1213/metadata_indices.rs", "pub(in crate::translation)");
generate(schema(releases.find(release => release.protocol === 769)),
  "java1214/metadata_indices.rs", "pub(in crate::translation)");
generate(schema(releases.find(release => release.protocol === 770)),
  "java1215/metadata_indices.rs", "pub(in crate::translation)");
generate(schema(releases.find(release => release.protocol === 773)),
  "java1219/metadata_indices.rs", "pub(in crate::translation)");
generate(schema(releases.find(release => release.protocol === 774)),
  "java12111/metadata_indices.rs", "pub(in crate::translation)");
generate(schema(releases.find(release => release.protocol === 775)),
  "java261/metadata_indices.rs", "pub(in crate::translation)");
