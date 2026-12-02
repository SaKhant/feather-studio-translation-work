const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { performance } = require('node:perf_hooks');

const root = path.resolve(__dirname, '..');
const source = fs.readFileSync(path.join(root, 'frontend/models/workspace.js'), 'utf8')
  .replace('export function createWorkspaceModels', 'function createWorkspaceModels');
const context = { module: { exports: {} }, exports: {}, console };
vm.runInNewContext(`${source}\nmodule.exports=createWorkspaceModels({currentWorkspaceSchema:6});`, context, {
  filename: 'frontend/models/workspace.js'
});
const models = context.module.exports;
const chaptersByBook = { 'large-book': [] };
for (let chapterIndex = 0; chapterIndex < 20; chapterIndex += 1) {
  const items = [];
  for (let paragraphIndex = 0; paragraphIndex < 500; paragraphIndex += 1) {
    items.push({
      id: `p-${chapterIndex}-${paragraphIndex}`,
      en: `Source paragraph ${chapterIndex}-${paragraphIndex}`,
      my: paragraphIndex % 3 === 0 ? `မြန်မာစာ ${chapterIndex}-${paragraphIndex}` : '',
      note: '', footnote: '', reviewStatus: 'Draft'
    });
  }
  chaptersByBook['large-book'].push({ id: `ch-${chapterIndex}`, title: `Chapter ${chapterIndex + 1}`, items });
}

const start = performance.now();
const normalized = models.normalizeWorkspacePayload({
  version: 1,
  books: [{ id: 'large-book', title: 'Large manuscript' }],
  chaptersByBook
});
const elapsed = performance.now() - start;
assert.equal(normalized.chaptersByBook['large-book'].length, 20);
assert.equal(normalized.chaptersByBook['large-book'][0].items.length, 500);
assert.equal(normalized.chaptersByBook['large-book'][0].items[0].my, 'မြန်မာစာ 0-0');
assert.ok(elapsed < 5000, `normalization took ${elapsed.toFixed(1)}ms`);
console.log(`Large manuscript performance check passed (${elapsed.toFixed(1)}ms for 10,000 paragraphs).`);
