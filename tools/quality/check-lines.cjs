const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '../..');
const fabric = path.resolve(root, '../loom/engine-fabric/src/main/java/dev/loom/fabric');
const sources = [
  ...['src', 'tools', 'extensions', 'crates', 'sdk', 'adapters'].flatMap((dir) =>
    fs.readdirSync(path.join(root, dir), {recursive:true})
      .filter(name => !name.split(path.sep).some(part=>['target','build','.gradle','node_modules','dist','.tanstack'].includes(part)) &&
        /\.(rs|js|jsx|ts|tsx|mjs|cjs|css|html|toml|md|wat|java|gradle|json|properties|kts|ps1|txt|yml|yaml)$/.test(name))
      .map((name) => path.join(root, dir, name))
  ),
  ...fs.readdirSync(fabric, { recursive: true })
    .filter((name) => path.basename(name).startsWith('Harness') && name.endsWith('.java'))
    .map((name) => path.join(fabric, name)),
  path.join(fabric, '../../../../resources/fabric.mod.json'),
  path.join(fabric, '../../../../resources/loom.mixins.json'),
  ...fs
    .readdirSync(root)
    .filter((name) => name.endsWith('.md') || name.endsWith('.toml'))
    .map((name) => path.join(root, name)),
];

let longest = 0;
let longestFile = '';
for (const file of sources) {
  const contents = fs.readFileSync(file, 'utf8');
  const lines = contents.replace(/\r?\n$/, '').split(/\r?\n/).length;
  if(lines>longest){longest=lines;longestFile=path.relative(root,file);}
  if (lines > 300) {
    console.error(path.relative(root, file), lines);
    process.exitCode = 1;
  }
}
console.log('Checked', sources.length, 'authored files. Longest:', longestFile, longest, 'lines.');
