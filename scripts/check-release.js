const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const read = name => fs.readFileSync(path.join(root, name), 'utf8');
const errors = [];
const packageJson = JSON.parse(read('package.json'));
const tauri = JSON.parse(read('src-tauri/tauri.conf.json'));
const cargo = read('src-tauri/Cargo.toml');
const cargoVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];

if (!cargoVersion || packageJson.version !== tauri.version || packageJson.version !== cargoVersion) {
  errors.push(`version mismatch: package=${packageJson.version}, tauri=${tauri.version}, cargo=${cargoVersion || 'missing'}`);
}
if (tauri.bundle?.createUpdaterArtifacts !== true) errors.push('bundle.createUpdaterArtifacts must be true');
const endpoint = String(tauri.plugins?.updater?.endpoints?.[0] || '');
if (!endpoint.includes('/releases/latest/download/latest.json')) errors.push('updater endpoint must target GitHub latest.json');
if (!String(tauri.plugins?.updater?.pubkey || '').trim() || /placeholder|YOUR_|_/.test(String(tauri.plugins?.updater?.pubkey || ''))) errors.push('updater pubkey is missing or still a placeholder');
const capabilities = JSON.parse(read('src-tauri/capabilities/default.json'));
for (const permission of ['updater:default', 'process:default']) {
  if (!capabilities.permissions?.includes(permission)) errors.push(`capability ${permission} is missing`);
}
if (!fs.existsSync(path.join(root, '.github/workflows/release.yml'))) errors.push('signed release workflow is missing');

if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`Release configuration passed for v${packageJson.version}.`);
