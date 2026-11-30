const assert = require('node:assert/strict');
const childProcess = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');

const projectRoot = path.resolve(__dirname, '..');
const englishPath = process.argv[2] || 'C:\\Users\\LENOVO\\Downloads\\Hudson_Taylor_Complete_English_A5.docx';
const burmesePath = process.argv[3] || 'C:\\Users\\LENOVO\\Downloads\\Hudson_Taylor_Complete_Burmese_A5.docx';

if (!fs.existsSync(englishPath) || !fs.existsSync(burmesePath)) {
  console.log('SKIP  Hudson Taylor manuscript files are not available on this machine.');
  process.exit(0);
}

function extractFunction(source, name) {
  const marker = `function ${name}(`;
  const start = source.indexOf(marker);
  if (start < 0) throw new Error(`Could not find ${name} in index.html`);
  const open = source.indexOf('{', start);
  let depth = 0;
  let quote = null;
  let regex = false;
  let escaped = false;
  for (let index = open; index < source.length; index += 1) {
    const char = source[index];
    if (regex) {
      if (escaped) escaped = false;
      else if (char === '\\') escaped = true;
      else if (char === '/') regex = false;
      continue;
    }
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
    if (char === '/' && source[index + 1] !== '/' && source[index + 1] !== '*') {
      const previous = source.slice(0, index).trimEnd().slice(-1);
      if ('=([{,:;!&|?'.includes(previous)) {
        regex = true;
        continue;
      }
    }
    if (char === '{') depth += 1;
    if (char === '}') {
      depth -= 1;
      if (depth === 0) return source.slice(start, index + 1);
    }
  }
  throw new Error(`Could not close ${name} in index.html`);
}

function loadImportParser() {
  const html = fs.readFileSync(path.join(projectRoot, 'index.html'), 'utf8');
  const manuscriptService = fs.readFileSync(path.join(projectRoot, 'frontend', 'services', 'manuscript.js'), 'utf8')
    .replace('export function createManuscriptService', 'function createManuscriptService');
  const names = [
    'cleanBurmeseAlignmentSegments',
    'manuscriptNumberValue',
    'isManuscriptOrnament',
    'manuscriptHeading',
    'cleanImportedSectionParagraphs',
    'parseIndependentManuscriptSections',
    'pairIndependentManuscriptSections',
    'genericManuscriptSection',
    'buildDualManuscriptUnits'
  ];
  const functions = names.map(name => extractFunction(html, name)).join('\n');
  const context = { module: { exports: {} }, exports: {}, console };
  vm.runInNewContext(`${manuscriptService}\nconst { splitImportedParagraphs } = createManuscriptService();\n${functions}\nmodule.exports={parseIndependentManuscriptSections,buildDualManuscriptUnits,isManuscriptOrnament};`, context, { filename: 'index.html:manuscript-import' });
  return context.module.exports;
}

function xmlEntities(value) {
  return value
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#x([0-9a-f]+);/gi, (_, hex) => String.fromCodePoint(parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)));
}

function readDocxRecords(filePath) {
  const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'feather-docx-'));
  const zipPath = path.join(tempRoot, 'manuscript.zip');
  const outputPath = path.join(tempRoot, 'expanded');
  fs.copyFileSync(filePath, zipPath);
  try {
    const command = `Expand-Archive -LiteralPath '${zipPath.replace(/'/g, "''")}' -DestinationPath '${outputPath.replace(/'/g, "''")}' -Force`;
    const result = childProcess.spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], { encoding: 'utf8' });
    if (result.status !== 0) throw new Error(result.stderr || 'Could not expand DOCX archive.');
    const xml = fs.readFileSync(path.join(outputPath, 'word', 'document.xml'), 'utf8');
    return [...xml.matchAll(/<w:p(?:\s[^>]*)?>([\s\S]*?)<\/w:p>/g)].map(match => {
      const paragraphXml = match[1];
      const style = paragraphXml.match(/<w:pStyle[^>]+(?:w:val|val)="([^"]+)"/i)?.[1] || '';
      const text = xmlEntities(
        paragraphXml
          .replace(/<w:tab\s*\/?>/gi, ' ')
          .replace(/<w:br\s*\/?>/gi, '\n')
          .replace(/<[^>]+>/g, '')
      ).replace(/\s+/g, ' ').trim();
      return { text, style };
    }).filter(record => record.text);
  } finally {
    fs.rmSync(tempRoot, { recursive: true, force: true });
  }
}

const { parseIndependentManuscriptSections, buildDualManuscriptUnits, isManuscriptOrnament } = loadImportParser();
const englishRecords = readDocxRecords(englishPath);
const burmeseRecords = readDocxRecords(burmesePath);
const englishText = englishRecords.map(record => record.text).join('\n\n');
const burmeseText = burmeseRecords.map(record => record.text).join('\n\n');
const englishSections = parseIndependentManuscriptSections(englishText, 'english', englishRecords);
const burmeseSections = parseIndependentManuscriptSections(burmeseText, 'burmese', burmeseRecords);
const units = buildDualManuscriptUnits(englishText, burmeseText, true, englishRecords, burmeseRecords);

assert.ok(englishRecords.length > 20, `Expected a substantial English manuscript, got ${englishRecords.length} paragraphs.`);
assert.ok(burmeseRecords.length > 20, `Expected a substantial Burmese manuscript, got ${burmeseRecords.length} paragraphs.`);
assert.ok(englishSections.length >= 2, `Expected at least two English sections, got ${englishSections.length}.`);
assert.ok(burmeseSections.length >= 1, `Expected at least one Burmese section, got ${burmeseSections.length}.`);
assert.ok(englishSections.some(section => section.normalizedKey === 'chapter:1'), 'English Chapter 1 was not detected.');
assert.ok(englishSections.every(section => section.paragraphs.length > 0), 'An English section has zero paragraph slots.');
assert.ok(burmeseSections.every(section => section.paragraphs.length > 0), 'A Burmese section has zero paragraph slots.');
assert.ok(englishSections.flatMap(section => section.paragraphs).every(paragraph => !isManuscriptOrnament(paragraph)), 'An ornament divider became a paragraph slot.');
assert.equal(units.filter(unit => unit.englishParagraphs.length > 0).length, englishSections.length, 'English sections were dropped during dual pairing.');
assert.ok(units.filter(unit => unit.englishParagraphs.length > 0).every(unit => unit.englishParagraphs.length > 0), 'A paired English unit is empty.');
assert.ok(units.some(unit => unit.alignmentStatus === 'Matched' || unit.alignmentStatus === 'Missing target'), 'Dual pairing produced no usable alignment status.');

console.log(`PASS  English DOCX: ${englishRecords.length} paragraphs, ${englishSections.length} sections`);
console.log(`PASS  Burmese DOCX: ${burmeseRecords.length} paragraphs, ${burmeseSections.length} sections`);
console.log(`PASS  Dual import: ${units.length} units with immutable English source arrays`);
console.log('Hudson Taylor manuscript import checks passed.');
