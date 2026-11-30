const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const projectRoot = path.resolve(__dirname, '..');
const frontendFiles = ['index.html', path.join('dist', 'index.html')];

function extractFunction(source, name) {
  const marker = `function ${name}(`;
  const start = source.indexOf(marker);
  if (start < 0) throw new Error(`Could not find ${name} in index.html`);
  const open = source.indexOf('{', start);
  let depth = 0;
  let quote = null;
  let escaped = false;
  for (let index = open; index < source.length; index += 1) {
    const char = source[index];
    if (quote) {
      if (escaped) escaped = false;
      else if (char === '\\') escaped = true;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === '"' || char === "'" || char === '`') {
      quote = char;
      continue;
    }
    if (char === '{') depth += 1;
    if (char === '}') {
      depth -= 1;
      if (depth === 0) return source.slice(start, index + 1);
    }
  }
  throw new Error(`Could not close ${name} in index.html`);
}

function loadWorkspaceNormalizers() {
  const moduleSource = fs.readFileSync(path.join(projectRoot, 'frontend', 'models', 'workspace.js'), 'utf8')
    .replace('export function createWorkspaceModels', 'function createWorkspaceModels');
  const context = { module: { exports: {} }, exports: {}, console };
  vm.runInNewContext(`
    ${moduleSource}
    module.exports = createWorkspaceModels({ currentWorkspaceSchema: 6 });
  `, context, { filename: 'index.html:data-safety' });
  return context.module.exports;
}

function test(name, callback) {
  callback();
  console.log(`PASS  ${name}`);
}

const { normalizeChapterRecord, normalizeWorkspacePayload, mergeWorkspacePayload } = loadWorkspaceNormalizers();

test('preserves an intentionally blank Burmese edit', () => {
  const chapter = normalizeChapterRecord({
    id: 'ch-1',
    items: [{ id: 'p-1', en: 'English source', my: '' }],
    englishParagraphs: ['English source'],
    burmeseParagraphs: ['stale Burmese text']
  });
  assert.equal(chapter.items[0].my, '');
  assert.equal(chapter.burmeseParagraphs[0], '');
});

test('recovers Burmese text from legacy parallel arrays when item fields are absent', () => {
  const chapter = normalizeChapterRecord({
    id: 'legacy-chapter',
    items: [{ en: 'English source' }],
    englishParagraphs: ['English source'],
    burmeseParagraphs: ['legacy Burmese translation']
  });
  assert.equal(chapter.items[0].my, 'legacy Burmese translation');
});

test('keeps English source immutable while normalizing IDs and arrays', () => {
  const chapter = normalizeChapterRecord({
    title: 'Chapter 1',
    items: [{ en: 'Locked English paragraph', my: 'မြန်မာစာ' }],
    englishParagraphs: ['different stale source'],
    burmeseParagraphs: []
  });
  assert.equal(chapter.items[0].en, 'Locked English paragraph');
  assert.equal(chapter.englishParagraphs[0], 'Locked English paragraph');
  assert.match(chapter.id, /^chapter-1$/);
  assert.match(chapter.items[0].id, /^paragraph-chapter-1-1$/);
});

test('migrates a legacy workspace without creating placeholder chapters', () => {
  const workspace = normalizeWorkspacePayload({
    version: 1,
    books: [{ id: 7, title: 'Hudson Taylor' }],
    chaptersByBook: {
      7: [{ id: 'foreword', title: 'Foreword', items: [{ en: 'Source', my: 'ဘာသာပြန်' }] }]
    }
  });
  assert.equal(workspace.schemaVersion, 6);
  assert.equal(workspace.chaptersByBook[7].length, 1);
  assert.equal(workspace.chaptersByBook[7][0].items[0].my, 'ဘာသာပြန်');
  assert.ok(Array.isArray(workspace.assignments));
  assert.ok(Array.isArray(workspace.glossary));
  assert.equal(workspace.aiConfig.model, 'gemini-3.8-flash');
});

test('merges conflicts without replacing current English or losing Burmese text', () => {
  const current = {
    version: 6,
    schemaVersion: 6,
    savedAt: '2026-11-30T12:00:00.000Z',
    books: [{ id: 1, title: 'Hudson Taylor' }],
    chaptersByBook: { 1: [{ id: 'ch-1', title: 'Chapter 1', items: [{ en: 'Current English source', my: '' }] }] }
  };
  const older = {
    version: 5,
    schemaVersion: 5,
    savedAt: '2026-11-30T11:00:00.000Z',
    books: [{ id: 1, title: 'Hudson Taylor' }],
    chaptersByBook: { 1: [{ id: 'ch-1', title: 'Chapter 1', items: [{ en: 'Older English source', my: 'ရှိပြီးသား မြန်မာစာ' }] }] }
  };
  const merged = mergeWorkspacePayload(current, older);
  const item = merged.chaptersByBook[1][0].items[0];
  assert.equal(item.en, 'Current English source');
  assert.equal(item.my, 'ရှိပြီးသား မြန်မာစာ');
});

test('root and production frontend files are byte-for-byte synchronized', () => {
  const root = fs.readFileSync(path.join(projectRoot, frontendFiles[0]));
  const dist = fs.readFileSync(path.join(projectRoot, frontendFiles[1]));
  assert.deepEqual(root, dist);
  const source = root.toString('utf8');
  assert.match(source, /pre-restore/);
  assert.match(source, /undoRestoreBtn/);
});

console.log('Data-safety checks passed.');
