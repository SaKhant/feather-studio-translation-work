const BURMESE_DIGITS = '၀၁၂၃၄၅၆၇၈၉';
const LATIN_DIGITS = '0123456789';

function normalizeText(value) {
  return String(value || '').replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').trim();
}

function splitParagraphs(text) {
  const normalized = normalizeText(text);
  if (!normalized) return [];
  const blocks = normalized.split(/\n\s*\n+/).map(value => value.trim()).filter(Boolean);
  return blocks.length > 1 ? blocks : normalized.split('\n').map(value => value.trim()).filter(Boolean);
}

function manuscriptNumberValue(raw) {
  const value = String(raw || '').trim().replace(/[၀-၉]/g, digit => LATIN_DIGITS[BURMESE_DIGITS.indexOf(digit)] || digit);
  if (/^\d+$/.test(value)) return Number(value);
  if (!/^[IVXLCDM]+$/i.test(value)) return null;
  const roman = { I: 1, V: 5, X: 10, L: 50, C: 100, D: 500, M: 1000 };
  let total = 0;
  let previous = 0;
  value.toUpperCase().split('').reverse().forEach(character => {
    const current = roman[character];
    if (current < previous) total -= current;
    else { total += current; previous = current; }
  });
  return total || null;
}

function isManuscriptOrnament(value) {
  return /^(?:❦|_+|-{3,}|~{3,}|\*{3,})$/.test(String(value || '').trim());
}

function cleanBurmeseAlignmentSegments(parts) {
  const values = (Array.isArray(parts) ? parts : splitParagraphs(parts || ''))
    .map(part => String(part || '').trim()).filter(Boolean).filter(value => !isManuscriptOrnament(value));
  const counts = new Map();
  values.forEach(value => counts.set(value, (counts.get(value) || 0) + 1));
  return values.filter((value, index) => {
    const latinHeader = /^[A-Z0-9 .,:;!?&()'"’\-/\n]+$/.test(value) && value.length <= 96;
    const knownHeader = /A\s+CHRISTIAN\s+BIOGRAPHY|\bJ\s+H\s+T\b|\bBIOGRAPHY\b/i.test(value);
    return !(latinHeader && (index < 6 || knownHeader || counts.get(value) > 1));
  });
}

function manuscriptHeading(text, language, style) {
  const value = String(text || '').trim().replace(/\s+/g, ' ');
  const styled = /heading|title|subtitle|chapter/i.test(String(style || ''));
  if (/^(?:FOREWORD|နိဒါန်း)(?:\s*[:\-–—].*)?$/iu.test(value)) return { type: 'foreword', rawTitle: value, title: 'Foreword', normalizedKey: 'foreword' };
  if (/^(?:INDEX|အညွှန်း)(?:\s*[:\-–—]?\s*\d*)?$/iu.test(value)) return { type: 'index', rawTitle: value, title: 'Index', normalizedKey: 'index' };
  const chapter = language === 'burmese'
    ? value.match(/^အခန်း\s*(?:\(\s*)?([၀-၉0-9]+|[IVXLCDM]+)(?:\s*\))?(?:\s*(?:[.:)\-–—]\s*|\s+)(.*))?$/iu)
    : value.match(/^(?:CHAPTER|CH\.?)\s+([0-9]+|[IVXLCDM]+)(?:\s*(?:[.:)\-–—]\s*|\s+)(.*))?$/i);
  if (chapter) {
    const order = manuscriptNumberValue(chapter[1]);
    if (Number.isInteger(order)) return { type: 'chapter', order, rawTitle: value, title: (chapter[2] || '').trim() || `Chapter ${order}`, normalizedKey: `chapter:${order}` };
  }
  const numbered = value.match(/^(?:SECTION\s+)?([၀-၉0-9]+|[IVXLCDM]+)\s*[.)\-:–—]\s*(.+)$/iu);
  if ((styled || value.length <= 120) && numbered) {
    const order = manuscriptNumberValue(numbered[1]);
    if (Number.isInteger(order)) return { type: 'chapter', order, rawTitle: value, title: numbered[2].trim() || `Chapter ${order}`, normalizedKey: `chapter:${order}` };
  }
  return null;
}

function cleanImportedSectionParagraphs(parts, language) {
  const values = (Array.isArray(parts) ? parts : []).map(value => String(value || '').trim()).filter(Boolean).filter(value => !isManuscriptOrnament(value));
  return language === 'burmese' ? cleanBurmeseAlignmentSegments(values) : values;
}

function parseIndependentManuscriptSections(rawText, language = 'english', records) {
  const entries = Array.isArray(records) && records.length
    ? records.map(record => ({ text: String(record.text || '').trim(), style: String(record.style || '') })).filter(record => record.text)
    : splitParagraphs(rawText || '').map(text => ({ text, style: '' }));
  if (!entries.length) return [];
  const preferredStart = entries.findIndex(entry => manuscriptHeading(entry.text, language, entry.style)?.type === 'foreword');
  const scanStart = preferredStart >= 0 ? preferredStart : 0;
  const markers = [];
  const end = entries.findIndex((entry, index) => index > scanStart && manuscriptHeading(entry.text, language, entry.style)?.type === 'index');
  for (let index = scanStart; index < (end >= 0 ? end : entries.length); index += 1) {
    const heading = manuscriptHeading(entries[index].text, language, entries[index].style);
    if (!heading || heading.type === 'index') continue;
    if (heading.type === 'foreword' && markers.some(marker => marker.type === 'foreword')) continue;
    markers.push({ ...heading, index });
  }
  return markers.map((marker, markerIndex) => {
    const next = markers[markerIndex + 1];
    const sectionEnd = next ? next.index : (end >= 0 ? end : entries.length);
    const segment = entries.slice(marker.index + 1, sectionEnd);
    let title = marker.title;
    let body = segment.map(entry => entry.text);
    if (marker.type === 'chapter' && marker.title === `Chapter ${marker.order}`) {
      const titleIndex = body.findIndex(value => value && !isManuscriptOrnament(value));
      if (titleIndex >= 0) { title = body[titleIndex]; body = body.slice(0, titleIndex).concat(body.slice(titleIndex + 1)); }
    }
    const paragraphs = cleanImportedSectionParagraphs(body, language);
    return { index: marker.index, rawTitle: marker.rawTitle, normalizedKey: marker.normalizedKey, type: marker.type, order: marker.type === 'foreword' ? 0 : marker.order, title, paragraphs, rawText: body.join('\n\n'), ornamentDividers: body.filter(isManuscriptOrnament), include: true };
  }).filter(section => section.paragraphs.length > 0);
}

function parseTextSections(rawText, language = 'english') {
  return parseIndependentManuscriptSections(rawText, language);
}

function parseDocxSections(records, language = 'english') {
  return parseIndependentManuscriptSections('', language, records);
}

function parseImportedSource({ format = 'txt', text = '', records = [], language = 'english' } = {}) {
  return String(format).toLowerCase() === 'docx'
    ? parseDocxSections(records, language)
    : parseTextSections(text, language);
}

function genericManuscriptSection(rawText, language, title) {
  const rawParts = splitParagraphs(rawText || '');
  const paragraphs = cleanImportedSectionParagraphs(rawParts, language);
  return paragraphs.length ? [{ index: 0, rawTitle: title, normalizedKey: 'chapter:1', type: 'chapter', order: 1, title, paragraphs, rawText: rawParts.join('\n\n'), ornamentDividers: rawParts.filter(isManuscriptOrnament), include: true }] : [];
}

function pairIndependentManuscriptSections(englishSections, burmeseSections) {
  const matches = Array(englishSections.length).fill(null);
  const used = new Set();
  englishSections.forEach((section, index) => {
    const match = burmeseSections.findIndex((candidate, candidateIndex) => !used.has(candidateIndex) && candidate.normalizedKey === section.normalizedKey);
    if (match >= 0) { matches[index] = burmeseSections[match]; used.add(match); }
  });
  let fallback = 0;
  englishSections.forEach((section, index) => {
    if (matches[index]) return;
    while (fallback < burmeseSections.length && used.has(fallback)) fallback += 1;
    if (fallback < burmeseSections.length) { matches[index] = burmeseSections[fallback]; used.add(fallback); fallback += 1; }
  });
  const pairs = englishSections.map((english, index) => {
    const burmese = matches[index];
    return { index, english, burmese, status: burmese ? 'Matched' : 'Missing target', matchMode: burmese && burmese.normalizedKey === english.normalizedKey ? 'key' : 'sequential' };
  });
  burmeseSections.forEach((burmese, index) => { if (!used.has(index)) pairs.push({ index: pairs.length, english: null, burmese, status: 'Missing source', matchMode: 'unmatched' }); });
  return pairs;
}

function buildDualManuscriptUnits(englishText, burmeseText, autoSplit, englishRecords, burmeseRecords) {
  const englishSections = autoSplit ? parseImportedSource({ format: englishRecords?.length ? 'docx' : 'txt', text: englishText, records: englishRecords, language: 'english' }) : genericManuscriptSection(englishText, 'english', 'Imported Manuscript');
  const parsedBurmese = parseImportedSource({ format: burmeseRecords?.length ? 'docx' : 'txt', text: burmeseText, records: burmeseRecords, language: 'burmese' });
  const burmeseSections = parsedBurmese.length ? parsedBurmese : genericManuscriptSection(burmeseText, 'burmese', 'Imported Translation');
  return pairIndependentManuscriptSections(englishSections, burmeseSections).map((pair, index) => {
    const english = pair.english, burmese = pair.burmese, source = english?.paragraphs?.slice() || [], target = burmese?.paragraphs?.slice() || [], section = english || burmese, order = english?.order ?? burmese?.order ?? index + 1;
    return { id: `dual-${index}`, type: section?.type || 'chapter', order, title: english?.title || burmese?.title || `Chapter ${order}`, rawTitle: english?.rawTitle || burmese?.rawTitle || '', paragraphs: source.slice(), englishParagraphs: source, burmeseParagraphs: target, rawText: english?.rawText || '', ornamentDividers: [...(english?.ornamentDividers || []), ...(burmese?.ornamentDividers || [])], include: true, alignmentStatus: pair.status, matchMode: pair.matchMode };
  });
}

function normalizeManuscriptUnitOrders(units) {
  let nextOrder = 1;
  (Array.isArray(units) ? units : []).forEach((unit, index) => {
    if (index === 0 && unit.type === 'foreword') { unit.order = 0; unit.title = 'Foreword'; }
    else { if (unit.type === 'foreword') unit.type = 'chapter'; unit.order = nextOrder++; if (!unit.title || unit.title === 'Foreword') unit.title = `Chapter ${unit.order}`; }
  });
  return units;
}

export function createManuscriptService() {
  return Object.freeze({ splitImportedParagraphs: splitParagraphs, parseTextSections, parseDocxSections, parseImportedSource, parseIndependentManuscriptSections, buildDualManuscriptUnits, normalizeManuscriptUnitOrders, cleanBurmeseAlignmentSegments, isManuscriptOrnament });
}
