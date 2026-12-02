/** Typed workspace mutation boundary. Views only pass domain records; this
 * service owns SQLite request shapes and browser fallback behavior. */
export function createWorkspaceMutationService({ gateway, isTauriApp, buildWorkspace, saveData, saveSettingsData, cacheWorkspace }) {
  const sqliteParagraphInputs = chapter => (chapter?.items || []).map((item, index) => ({
    id: String(item?.id || `paragraph-${chapter.id}-${index + 1}`),
    en: String(item?.en ?? ''),
    my: String(item?.my ?? ''),
    note: String(item?.note ?? ''),
    footnote: String(item?.footnote ?? ''),
    reviewStatus: String(item?.reviewStatus || 'Draft')
  }));
  const sqliteChapterInput = chapter => ({
    id: String(chapter?.id || ''),
    title: String(chapter?.title || ''),
    chapterOrder: Number(chapter?.manuscriptOrder ?? 0),
    paragraphs: sqliteParagraphInputs(chapter)
  });
  const sqliteBookInput = book => ({
    id: String(book?.id || ''),
    title: String(book?.title || ''),
    author: String(book?.author || ''),
    status: String(book?.status || 'Draft'),
    updated: String(book?.updated || 'Just now'),
    rawJson: JSON.stringify(book || {})
  });
  const sqliteChapterMutationInput = (book, chapter) => ({
    bookId: String(book?.id || ''),
    chapter: sqliteChapterInput(chapter)
  });
  const persistParagraph = (chapter, index) => {
    const item = chapter?.items?.[index];
    if (!item) return Promise.resolve(false);
    const patch = { chapterId: String(chapter.id || ''), paragraphId: String(item.id || ''), paragraphOrder: index, burmese: String(item.my ?? ''), note: String(item.note ?? ''), footnote: String(item.footnote ?? ''), reviewStatus: String(item.reviewStatus || 'Draft') };
    if (!isTauriApp()) {
      saveData();
      return Promise.resolve(true);
    }
    return Promise.resolve(gateway.updateParagraph(patch))
      .then(async ok => ok || Boolean(await saveData()))
      .catch(async () => Boolean(await saveData()));
  };
  const persistBook = async (operation, book) => {
    if (!isTauriApp()) { await saveSettingsData(); return true; }
    const result = operation === 'create' ? await gateway.createBook(sqliteBookInput(book)) : operation === 'update' ? await gateway.updateBook(sqliteBookInput(book)) : await gateway.deleteBook(String(book?.id || ''));
    cacheWorkspace(buildWorkspace());
    if (!result) { await saveData(); return false; }
    await saveSettingsData(); return true;
  };
  const persistChapter = async (operation, book, chapter) => {
    if (!isTauriApp()) { await saveSettingsData(); return true; }
    const result = operation === 'create' ? await gateway.createChapter(sqliteChapterMutationInput(book, chapter)) : operation === 'update' ? await gateway.updateChapter(sqliteChapterMutationInput(book, chapter)) : await gateway.deleteChapter(String(book?.id || ''), String(chapter?.id || ''));
    cacheWorkspace(buildWorkspace());
    if (!result) { await saveData(); return false; }
    await saveSettingsData(); return true;
  };
  const persistChapterTransaction = async (book, chapter) => {
    const workspacePayload = buildWorkspace(); cacheWorkspace(workspacePayload);
    if (!isTauriApp()) { await saveSettingsData(); return true; }
    const ok = await gateway.saveChapter({ bookId: String(book.id), chapter: sqliteChapterInput(chapter), workspacePayload });
    if (!ok) { await saveData(); return false; }
    await saveSettingsData(); return true;
  };
  const persistImportedChaptersTransaction = async (book, chapters, sourceKind, sourceName) => {
    const workspacePayload = buildWorkspace(); cacheWorkspace(workspacePayload);
    if (!isTauriApp()) { await saveSettingsData(); return true; }
    const ok = await gateway.importChapters({ bookId: String(book.id), chapters: chapters.map(sqliteChapterInput), sourceKind: String(sourceKind || 'import'), sourceName: String(sourceName || ''), workspacePayload });
    if (!ok) { await saveData(); return false; }
    await saveSettingsData(); return true;
  };
  const persistAlignmentTransaction = async (chapter, strategy) => {
    const pairs = sqliteParagraphInputs(chapter).map((item, index) => ({ paragraphId: item.id, paragraphOrder: index, burmese: item.my }));
    if (!isTauriApp()) { await saveData(); return true; }
    const ok = await gateway.applyAlignment({ chapterId: String(chapter.id), strategy: String(strategy || 'rule'), pairs });
    if (!ok) { await saveData(); return false; }
    cacheWorkspace(buildWorkspace()); await saveSettingsData(); return true;
  };
  return Object.freeze({ persistParagraph, persistBook, persistChapter, persistChapterTransaction, persistImportedChaptersTransaction, persistAlignmentTransaction });
}
