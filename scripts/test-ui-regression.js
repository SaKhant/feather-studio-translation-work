const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const projectRoot = path.resolve(__dirname, '..');
const rootPath = path.join(projectRoot, 'index.html');
const distPath = path.join(projectRoot, 'dist', 'index.html');
const html = fs.readFileSync(rootPath, 'utf8');
const dist = fs.readFileSync(distPath, 'utf8');

assert.equal(html, dist, 'root and production HTML must remain byte-for-byte identical');
[
  'data-brand-avatar',
  'Import Dual-Manuscripts',
  'data-action="open-add-chapter"',
  'AI Alignment',
  'Translate Full Chapter',
  'Check for Updates',
  'createAlignmentService',
  'createWorkspaceGateway',
  'feather-cushion-clip'
].forEach(marker => assert.ok(html.includes(marker), `UI contract is missing: ${marker}`));

assert.match(html, /\.modal-backdrop\{position:fixed;inset:0;width:100vw;height:100vh/);
assert.match(html, /\.para-status-pill[^\n]*border-radius:9999px/);
assert.match(html, /data-theme="light"[\s\S]*data-theme="dark"[\s\S]*data-theme="pink-light"[\s\S]*data-theme="pink-dark"[\s\S]*data-theme="system"/);
assert.match(html, /window\.addEventListener\('beforeunload'/);
assert.match(html, /onCloseRequested/);
assert.match(html, /downloadAndInstall/);
assert.match(html, /Promise\.race\(\[WorkspaceGateway\.flush\(\),flushTimeout\]\)/);
assert.doesNotMatch(html, /Selected book details|BOOK INFORMATION/);
assert.doesNotMatch(html, /v0\.2\.1.*backup|LUNE-Safety/i);

console.log('UI regression checks passed (theme, modal, editor, updater, and synchronized production HTML).');
