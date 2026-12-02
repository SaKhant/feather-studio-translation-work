import { createAutosaveQueue, createSerialQueue } from './autosave.js';

/**
 * Tauri persistence service.
 * Workspace reads and writes must go through the native SQLite-backed command;
 * settings may still use the filesystem API as a compatibility fallback.
 * Browser localStorage is updated by the UI as a cache, never as the native
 * workspace authority.
 */
export function createJsonStorageService({ workspaceFile, settingsFile, isTauriApp }) {
  const fileCommand = filename => filename === settingsFile ? 'save_settings_json' : 'save_workspace_json';
  const readCommand = filename => filename === settingsFile ? 'load_settings_json' : 'load_workspace_json';

  const tauriWriteJsonFile = async (filename, payloadText) => {
    const tauri = window.__TAURI__;
    if (tauri?.core?.invoke) {
      try {
        await tauri.core.invoke(fileCommand(filename), { content: payloadText });
        return true;
      } catch (error) {
        console.warn('Feather native persistence write failed:', error);
        if (filename === workspaceFile) return false;
      }
    }
    if (filename === workspaceFile) return false;
    if (tauri?.fs?.writeTextFile && tauri?.path?.appDataDir) {
      try {
        const dir = await tauri.path.appDataDir();
        const fullPath = tauri.path.join
          ? await tauri.path.join(dir, filename)
          : (dir.endsWith('/') || dir.endsWith('\\') ? dir + filename : dir + '/' + filename);
        if (tauri.fs.mkdir) await tauri.fs.mkdir(dir, { recursive: true }).catch(() => {});
        await tauri.fs.writeTextFile(fullPath, payloadText);
        return true;
      } catch (error) {
        console.warn('Feather FS JSON write failed:', error);
      }
    }
    return false;
  };

  const tauriReadJsonFile = async filename => {
    const tauri = window.__TAURI__;
    if (tauri?.core?.invoke) {
      try {
        return await tauri.core.invoke(readCommand(filename));
      } catch (error) {
        console.warn('Feather native persistence read failed:', error);
        if (filename === workspaceFile) return null;
      }
    }
    if (filename === workspaceFile) return null;
    if (tauri?.fs?.readTextFile && tauri?.path?.appDataDir) {
      try {
        const dir = await tauri.path.appDataDir();
        const fullPath = tauri.path.join
          ? await tauri.path.join(dir, filename)
          : (dir.endsWith('/') || dir.endsWith('\\') ? dir + filename : dir + '/' + filename);
        return await tauri.fs.readTextFile(fullPath);
      } catch (error) {
        console.warn('Feather FS JSON read failed:', error);
      }
    }
    return null;
  };

  const nativeMutationQueue = createSerialQueue({
    onError: error => console.warn('Feather native mutation failed:', error)
  });
  const workspaceWriteQueue = createAutosaveQueue({
    write: payload => nativeMutationQueue.enqueue(() => tauriWriteJsonFile(workspaceFile, payload)),
    onError: error => console.warn('Feather workspace autosave failed:', error)
  });
  const settingsWriteQueue = createAutosaveQueue({
    write: payload => nativeMutationQueue.enqueue(() => tauriWriteJsonFile(settingsFile, payload)),
    onError: error => console.warn('Feather settings autosave failed:', error)
  });
  const paragraphWriteQueues = new Map();

  const queueTauriWrite = (filename, payloadText) => {
    if (!isTauriApp()) return Promise.resolve(false);
    return filename === workspaceFile
      ? workspaceWriteQueue.enqueue(payloadText)
      : settingsWriteQueue.enqueue(payloadText);
  };

  const getParagraphWriteQueue = patch => {
    const key = `${String(patch?.chapterId || '')}:${String(patch?.paragraphId || '')}`;
    let queue = paragraphWriteQueues.get(key);
    if (!queue) {
      queue = createAutosaveQueue({
        write: latestPatch => nativeMutationQueue.enqueue(() => invokeSqlite('update_paragraph', { request: latestPatch })),
        onError: error => console.warn('Feather paragraph autosave failed:', error)
      });
      paragraphWriteQueues.set(key, queue);
    }
    return queue;
  };

  const updateParagraph = patch => {
    if (!isTauriApp()) return false;
    return getParagraphWriteQueue(patch).enqueue(patch);
  };

  const invokeSqlite = async (command, args) => {
    const tauri = window.__TAURI__;
    if (!tauri?.core?.invoke) return false;
    await tauri.core.invoke(command, args);
    return true;
  };

  const invokeSqliteRead = async (command, args) => {
    if (!isTauriApp()) return null;
    const tauri = window.__TAURI__;
    if (!tauri?.core?.invoke) return null;
    try {
      return await tauri.core.invoke(command, args);
    } catch (error) {
      console.warn(`Feather SQLite ${command} read failed:`, error);
      return null;
    }
  };

  const invokeSqliteTransaction = async (command, request) => {
    if (!isTauriApp()) return false;
    const tauri = window.__TAURI__;
    if (!tauri?.core?.invoke) return false;
    return nativeMutationQueue.enqueue(() => invokeSqlite(command, { request }));
  };

  return Object.freeze({
    queueTauriWrite,
    tauriWriteJsonFile,
    tauriReadJsonFile,
    tauriWriteWorkspace: payload => queueTauriWrite(workspaceFile, payload),
    updateParagraph,
    readSqliteWorkspace: () => invokeSqliteRead('load_workspace_json'),
    readSqliteBooks: () => invokeSqliteRead('list_books'),
    readSqliteChapters: bookId => invokeSqliteRead('list_chapters', { bookId: String(bookId) }),
    readSqliteParagraphs: chapterId => invokeSqliteRead('list_paragraphs', { chapterId: String(chapterId) }),
    switchWorkspaceScope: accountId => {
      const scope = String(accountId || 'local');
      return nativeMutationQueue.enqueue(async () => {
        // Nested Rust request structs keep their Serde snake_case field names.
        // Sending accountId made Tauri reject every Local/Cloud/Team switch.
        await invokeSqlite('switch_workspace_scope', { request: { account_id: scope } });
        return scope;
      });
    },
    workspaceStorageStatus: () => invokeSqliteRead('workspace_storage_status'),
    listWorkspaceRevisions: () => invokeSqliteRead('list_workspace_revisions'),
    loadWorkspaceRevision: revisionId => invokeSqliteRead('load_workspace_revision', { revisionId: Number(revisionId) }),
    createBook: request => invokeSqliteTransaction('create_book', request),
    updateBook: request => invokeSqliteTransaction('update_book', request),
    deleteBook: bookId => invokeSqliteTransaction('delete_book', { bookId: String(bookId) }),
    createChapter: request => invokeSqliteTransaction('create_chapter', request),
    updateChapter: request => invokeSqliteTransaction('update_chapter', request),
    deleteChapter: (bookId, chapterId) => invokeSqliteTransaction('delete_chapter', { bookId: String(bookId), chapterId: String(chapterId) }),
    saveSecret: (accountId, secret) => invokeSqliteTransaction('save_secret', { accountId: String(accountId || 'local'), secret: String(secret || '') }),
    loadSecret: accountId => invokeSqliteRead('load_secret', { request: { accountId: String(accountId || 'local') } }),
    deleteSecret: accountId => invokeSqliteTransaction('delete_secret', { accountId: String(accountId || 'local') }),
    saveChapterTransaction: request => invokeSqliteTransaction('save_chapter_transaction', request),
    importChaptersTransaction: request => invokeSqliteTransaction('import_chapters_transaction', request),
    applyAlignmentTransaction: request => invokeSqliteTransaction('apply_alignment_transaction', request),
    tauriReadWorkspace: () => tauriReadJsonFile(workspaceFile),
    tauriReadLegacyWorkspace: async () => {
      try {
        return window.__TAURI__?.core?.invoke
          ? await window.__TAURI__.core.invoke('load_legacy_workspace_json')
          : null;
      } catch {
        return null;
      }
    },
    pendingWrites: async () => {
      await Promise.all([
        workspaceWriteQueue.flush(),
        settingsWriteQueue.flush(),
        ...[...paragraphWriteQueues.values()].map(queue => queue.flush())
      ]);
      await nativeMutationQueue.flush();
    }
  });
}
