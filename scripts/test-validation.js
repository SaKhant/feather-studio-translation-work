const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const projectRoot = path.resolve(__dirname, '..');

function loadModule(relativePath, exportNames) {
  const source = fs.readFileSync(path.join(projectRoot, relativePath), 'utf8')
    .replace(/export function /g, 'function ');
  const context = { module: { exports: {} }, exports: {}, console };
  const exportsCode = `module.exports={${exportNames.join(',')}};`;
  vm.runInNewContext(`${source}\n${exportsCode}`, context, { filename: relativePath });
  return context.module.exports;
}

const { createWorkspaceModels } = loadModule('frontend/models/workspace.js', ['createWorkspaceModels']);
const { validateBackupPayload, validateSettingsPayload, validateUpdateMetadata, validateWorkspacePayload } = loadModule('frontend/models/validation.js', [
  'validateBackupPayload',
  'validateSettingsPayload',
  'validateUpdateMetadata',
  'validateWorkspacePayload'
]);
const models = createWorkspaceModels({ currentWorkspaceSchema: 6 });

function test(name, callback) {
  callback();
  console.log(`PASS  ${name}`);
}

const workspace = models.normalizeWorkspacePayload({
  version: 1,
  books: [{ id: 1, title: 'Hudson Taylor' }],
  chaptersByBook: {
    1: [{ id: 'ch-1', title: 'Foreword', items: [{ en: 'Source', my: 'မြန်မာစာ' }, { en: 'Second source', my: '' }] }]
  }
});

test('accepts normalized workspace and preserves Burmese text', () => {
  const result = validateWorkspacePayload(workspace);
  assert.equal(result.valid, true, result.errors.join('; '));
  assert.equal(workspace.chaptersByBook[1][0].items[0].my, 'မြန်မာစာ');
  assert.equal(workspace.chaptersByBook[1][0].items[1].my, '');
});

test('rejects malformed chapter structure before editor use', () => {
  const result = validateWorkspacePayload({ books: [{ id: 1 }], chaptersByBook: { 1: [{ id: 'ch-1', items: [{}] }] } });
  assert.equal(result.valid, false);
  assert.ok(result.errors.some(error => error.includes('englishParagraphs')));
});

test('validates backup round-trip without changing translations', () => {
  const backup = JSON.parse(JSON.stringify(workspace));
  const result = validateBackupPayload(backup);
  assert.equal(result.valid, true, result.errors.join('; '));
  assert.equal(backup.chaptersByBook[1][0].items[0].my, 'မြန်မာစာ');
});

test('migrates legacy workspace into the current validated shape', () => {
  const migrated = models.normalizeWorkspacePayload({ version: 1, books: [{ id: 2, title: 'Legacy' }] });
  assert.equal(migrated.schemaVersion, 6);
  assert.equal(validateWorkspacePayload(migrated).valid, true);
  assert.equal(typeof migrated.chaptersByBook, 'object');
});

test('accepts safe settings and rejects invalid theme values', () => {
  assert.equal(validateSettingsPayload({ theme: 'pink-dark', soundEnabled: true }).valid, true);
  assert.equal(validateSettingsPayload({ theme: 'pink-light', stylePreset: 'sakura' }).valid, true);
  assert.equal(validateSettingsPayload({ theme: 'neon-green' }).valid, false);
  assert.equal(validateSettingsPayload({ stylePreset: 'neon' }).valid, false);
});

test('accepts complete updater metadata and rejects missing version', () => {
  assert.equal(validateUpdateMetadata({ version: '0.2.6', body: 'Fixes' }).valid, true);
  assert.equal(validateUpdateMetadata({ body: 'Malformed update' }).valid, false);
});

console.log('Validation checks passed.');
