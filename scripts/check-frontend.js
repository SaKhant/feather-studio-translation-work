const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const projectRoot = path.resolve(__dirname, '..');
const rootHtmlPath = path.join(projectRoot, 'index.html');
const distHtmlPath = path.join(projectRoot, 'dist', 'index.html');

function walkJavaScript(directory) {
  return fs.readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const fullPath = path.join(directory, entry.name);
    if (entry.isDirectory()) return walkJavaScript(fullPath);
    return entry.name.endsWith('.js') ? [fullPath] : [];
  });
}

function validateModule(filePath) {
  new vm.SourceTextModule(fs.readFileSync(filePath, 'utf8'), { identifier: filePath });
}

function validateHtml(filePath) {
  const html = fs.readFileSync(filePath, 'utf8');
  assert.match(html, /<script type="module">/, `${filePath} must contain a module script`);
  const imports = [...html.matchAll(/from\s+['"](\.\/[^'"]+)['"]/g)].map(match => match[1]);
  imports.forEach(relativePath => assert.ok(fs.existsSync(path.resolve(path.dirname(filePath), relativePath)), `${filePath} imports missing ${relativePath}`));
  const appStart = html.indexOf('import { createAiJobs');
  const appEnd = html.indexOf('</script>', appStart);
  assert.ok(appStart >= 0 && appEnd > appStart, `${filePath} app module script is missing`);
  const appCode = html.slice(appStart, appEnd).replace(/^import[^;]+;\s*/gm, '');
  new vm.Script(appCode, { filename: filePath });
}

const rootHtml = fs.readFileSync(rootHtmlPath);
const distHtml = fs.readFileSync(distHtmlPath);
assert.deepEqual(rootHtml, distHtml, 'index.html and dist/index.html must be byte-for-byte identical');

const sourceModules = walkJavaScript(path.join(projectRoot, 'frontend'));
sourceModules.forEach(sourcePath => {
  const relative = path.relative(path.join(projectRoot, 'frontend'), sourcePath);
  const distPath = path.join(projectRoot, 'dist', 'frontend', relative);
  assert.ok(fs.existsSync(distPath), `Missing production module: dist/frontend/${relative}`);
  assert.deepEqual(fs.readFileSync(sourcePath), fs.readFileSync(distPath), `Frontend module copies differ: frontend/${relative}`);
  validateModule(sourcePath);
});

validateHtml(rootHtmlPath);
validateHtml(distHtmlPath);
console.log(`Frontend checks passed (${sourceModules.length} modules).`);
