function splitSegments(splitParagraphs, value) {
  return splitParagraphs(value || '');
}

function buildRuleAlignment(splitParagraphs, sourceText, draftText) {
  const sourceParts = splitSegments(splitParagraphs, sourceText);
  const draftParts = splitSegments(splitParagraphs, draftText);
  const pairs = sourceParts.map((en, index) => {
    if (!draftParts.length) return { en, my: '' };
    const start = Math.floor(index * draftParts.length / sourceParts.length);
    const end = Math.max(start + 1, Math.ceil((index + 1) * draftParts.length / sourceParts.length));
    return { en, my: draftParts.slice(start, end).join('\n\n') };
  });
  return { sourceParts, draftParts, pairs };
}

function parseAiAlignmentResponse(raw, sourceParts, draftParts) {
  const cleaned = String(raw || '').trim().replace(/^```(?:json)?\s*/i, '').replace(/\s*```$/, '');
  const parsed = JSON.parse(cleaned);
  const values = Array.isArray(parsed) ? parsed : (parsed?.pairs || parsed?.alignment || parsed?.items || []);
  if (!Array.isArray(values) || !values.length) throw new Error('AI returned no alignment pairs.');
  const entries = values.map((entry, index) => {
    if (!entry || typeof entry !== 'object') throw new Error(`AI pair ${index + 1} is malformed.`);
    return {
      english: Array.isArray(entry.englishIndices) ? entry.englishIndices : (Number.isInteger(entry.englishIndex) ? [entry.englishIndex] : []),
      burmese: Array.isArray(entry.burmeseIndices) ? entry.burmeseIndices : (Number.isInteger(entry.burmeseIndex) ? [entry.burmeseIndex] : [])
    };
  });
  if (entries.some(entry => !entry.english.length)) throw new Error('AI alignment omitted an English paragraph index.');
  const allEnglish = entries.flatMap(entry => entry.english);
  const allBurmese = entries.flatMap(entry => entry.burmese);
  const englishOneBased = Math.min(...allEnglish) >= 1 && Math.max(...allEnglish) === sourceParts.length;
  const burmeseOneBased = allBurmese.length > 0 && Math.min(...allBurmese) >= 1 && Math.max(...allBurmese) === draftParts.length;
  const aligned = Array(sourceParts.length).fill('');
  const seenEnglish = new Set();
  const seenBurmese = new Set();
  entries.forEach(entry => {
    const english = entry.english.map(value => englishOneBased ? value - 1 : value);
    const burmese = entry.burmese.map(value => burmeseOneBased ? value - 1 : value);
    english.forEach(index => {
      if (!Number.isInteger(index) || index < 0 || index >= sourceParts.length || seenEnglish.has(index)) throw new Error('AI alignment repeated or returned an invalid English paragraph index.');
      seenEnglish.add(index);
    });
    burmese.forEach(index => {
      if (!Number.isInteger(index) || index < 0 || index >= draftParts.length || seenBurmese.has(index)) throw new Error('AI alignment reused or returned an invalid Burmese paragraph index.');
      seenBurmese.add(index);
    });
    english.forEach(index => { aligned[index] = burmese.map(draftIndex => draftParts[draftIndex]).filter(Boolean).join('\n\n'); });
  });
  if (seenEnglish.size !== sourceParts.length) throw new Error('AI alignment did not return exactly one mapping for every English paragraph.');
  return aligned;
}

export function createAlignmentService({ splitParagraphs }) {
  return Object.freeze({
    buildRuleAlignment: (sourceText, draftText) => buildRuleAlignment(splitParagraphs, sourceText, draftText),
    parseAiAlignmentResponse
  });
}
