/**
 * Workspace, chapter, and paragraph model helpers.
 *
 * These functions deliberately preserve Feather's existing JSON contract:
 * `books`, `chaptersByBook`, `items[]`, `englishParagraphs[]`, and
 * `burmeseParagraphs[]` remain the public storage shape.
 */
export function createWorkspaceModels({ currentWorkspaceSchema = 6, defaultGeminiModel = 'gemini-3.8-flash' } = {}) {
  const nonEmptyText = value => typeof value === 'string' && value.trim() ? value : '';
  const stableRecordId = (value, prefix, index) => {
    const existing = String(value ?? '').trim();
    return existing || `${prefix}-${index + 1}`;
  };

  const normalizeChapterRecord = chapter => {
    const rawRecord = chapter && typeof chapter === 'object' ? chapter : {};
    const chapterId = stableRecordId(rawRecord.id, 'chapter', 0);
    const record = { ...rawRecord, id: chapterId };
    const items = Array.isArray(record.items) ? record.items : [];
    const english = Array.isArray(record.englishParagraphs) ? record.englishParagraphs : [];
    const burmese = Array.isArray(record.burmeseParagraphs) ? record.burmeseParagraphs : [];
    const length = Math.max(items.length, english.length, burmese.length);
    const normalizedItems = Array.from({ length }, (_, index) => {
      const item = items[index] && typeof items[index] === 'object' ? items[index] : {};
      const hasEnglish = Object.prototype.hasOwnProperty.call(item, 'en');
      const hasBurmese = Object.prototype.hasOwnProperty.call(item, 'my');
      return {
        ...item,
        id: stableRecordId(item.id, `paragraph-${chapterId}`, index),
        en: hasEnglish ? String(item.en ?? '') : nonEmptyText(english[index]),
        my: hasBurmese ? String(item.my ?? '') : nonEmptyText(burmese[index]),
        note: typeof item.note === 'string' ? item.note : '',
        footnote: typeof item.footnote === 'string' ? item.footnote : '',
        reviewStatus: item.reviewStatus || 'Draft'
      };
    });
    return {
      ...record,
      items: normalizedItems,
      englishParagraphs: normalizedItems.map(item => item.en || ''),
      burmeseParagraphs: normalizedItems.map(item => item.my || '')
    };
  };

  const migrateWorkspacePayload = data => {
    if (!data || typeof data !== 'object') return null;
    const sourceVersion = Number(data.schemaVersion ?? data.version ?? 1);
    const migrated = { ...data };
    if (sourceVersion < 2 && !migrated.chaptersByBook) migrated.chaptersByBook = {};
    if (sourceVersion < 3 && !migrated.activeChapterByBook) migrated.activeChapterByBook = {};
    if (sourceVersion < 4 && !migrated.assignments) migrated.assignments = [];
    if (sourceVersion < 5 && !migrated.glossary) migrated.glossary = [];
    if (sourceVersion < 6 && !migrated.aiConfig) {
      migrated.aiConfig = {
        provider: 'gemini',
        apiKey: '',
        model: defaultGeminiModel,
        tonePreset: 'literary',
        customTone: ''
      };
    }
    return migrated;
  };

  const normalizeWorkspacePayload = data => {
    data = migrateWorkspacePayload(data);
    if (!data || !Array.isArray(data.books)) return null;
    const books = data.books.map((book, index) => ({ ...book, id: book?.id ?? index + 1 }));
    const sourceChapters = data.chaptersByBook && typeof data.chaptersByBook === 'object'
      ? data.chaptersByBook
      : {};
    const chaptersByBook = {};
    Object.entries(sourceChapters).forEach(([bookId, chapters]) => {
      chaptersByBook[bookId] = Array.isArray(chapters)
        ? chapters.map((chapter, index) => normalizeChapterRecord({
          ...chapter,
          id: stableRecordId(chapter?.id, `chapter-${bookId}`, index)
        }))
        : [];
    });
    return {
      ...data,
      version: currentWorkspaceSchema,
      schemaVersion: currentWorkspaceSchema,
      books,
      chaptersByBook
    };
  };

  const mergeChapterRecord = (primary, fallback) => {
    const a = normalizeChapterRecord(primary);
    const b = normalizeChapterRecord(fallback);
    const length = Math.max(a.items.length, b.items.length);
    const items = Array.from({ length }, (_, index) => {
      const ai = a.items[index] || {};
      const bi = b.items[index] || {};
      return {
        ...bi,
        ...ai,
        id: stableRecordId(ai.id || bi.id, `paragraph-${a.id || b.id || 'chapter'}`, index),
        en: String(ai.en ?? bi.en ?? ''),
        my: nonEmptyText(ai.my) || nonEmptyText(bi.my),
        note: ai.note || bi.note || '',
        footnote: ai.footnote || bi.footnote || '',
        reviewStatus: ai.reviewStatus || bi.reviewStatus || 'Draft'
      };
    });
    return {
      ...b,
      ...a,
      items,
      englishParagraphs: items.map(item => item.en || ''),
      burmeseParagraphs: items.map(item => item.my || '')
    };
  };

  const mergeWorkspacePayload = (first, second) => {
    const a = normalizeWorkspacePayload(first);
    const b = normalizeWorkspacePayload(second);
    if (!a) return b;
    if (!b) return a;
    const aTime = Date.parse(a.savedAt || '') || 0;
    const bTime = Date.parse(b.savedAt || '') || 0;
    const main = aTime >= bTime ? a : b;
    const other = main === a ? b : a;
    const bookMap = new Map();
    [...other.books, ...main.books].forEach(book => {
      const key = String(book.id);
      bookMap.set(key, { ...(bookMap.get(key) || {}), ...book });
    });
    const books = main.books
      .map(book => bookMap.get(String(book.id)))
      .concat(other.books.filter(book => !main.books.some(item => String(item.id) === String(book.id))));
    const chaptersByBook = {};
    const bookIds = new Set([
      ...Object.keys(other.chaptersByBook || {}),
      ...Object.keys(main.chaptersByBook || {})
    ]);
    bookIds.forEach(bookId => {
      const primary = main.chaptersByBook?.[bookId] || [];
      const fallback = other.chaptersByBook?.[bookId] || [];
      const fallbackById = new Map(fallback.map((chapter, index) => [String(chapter.id || `index:${index}`), chapter]));
      const used = new Set();
      chaptersByBook[bookId] = primary.map((chapter, index) => {
        const key = String(chapter.id || `index:${index}`);
        const match = fallbackById.get(key) || fallback.find(candidate =>
          String(candidate.title || '').trim() === String(chapter.title || '').trim() &&
          Number(candidate.manuscriptOrder || 0) === Number(chapter.manuscriptOrder || 0)
        );
        if (match) used.add(match);
        return match ? mergeChapterRecord(chapter, match) : normalizeChapterRecord(chapter);
      });
      fallback.forEach((chapter, index) => {
        if (!used.has(chapter) && !primary.some((item, primaryIndex) =>
          String(item.id || `index:${primaryIndex}`) === String(chapter.id || `index:${index}`)
        )) chaptersByBook[bookId].push(normalizeChapterRecord(chapter));
      });
    });
    return {
      ...other,
      ...main,
      books,
      chaptersByBook,
      selected: main.selected || other.selected,
      activeChapterByBook: {
        ...(other.activeChapterByBook || {}),
        ...(main.activeChapterByBook || {})
      }
    };
  };

  return Object.freeze({
    nonEmptyText,
    stableRecordId,
    normalizeChapterRecord,
    migrateWorkspacePayload,
    normalizeWorkspacePayload,
    mergeChapterRecord,
    mergeWorkspacePayload
  });
}
