/**
 * Tauri persistence service.
 * Workspace reads and writes must go through the native SQLite-backed command;
 * settings may still use the filesystem API as a compatibility fallback.
 */
export function createJsonStorageService({ workspaceFile, settingsFile, isTauriApp }) {
  let workspaceWriteQueue = Promise.resolve();
  let settingsWriteQueue = Promise.resolve();
  const fileCommand = filename => filename === settingsFile ? 'save_settings_json' : 'save_workspace_json';
  const readCommand = filename => filename === settingsFile ? 'load_settings_json' : 'load_workspace_json';

  const queueTauriWrite = (filename, payloadText) => {
    if (!isTauriApp()) return Promise.resolve(false);
    const isWorkspace = filename === workspaceFile;
    const queue = isWorkspace ? workspaceWriteQueue : settingsWriteQueue;
    const next = queue
      .then(() => tauriWriteJsonFile(filename, payloadText))
      .catch(error => {
        console.warn('Feather persistent storage write failed:', error);
        return false;
      });
    if (isWorkspace) workspaceWriteQueue = next;
    else settingsWriteQueue = next;
    return next;
  };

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

  const updateParagraph = async patch => {
    if (!isTauriApp()) return false;
    const tauri = window.__TAURI__;
    if (!tauri?.core?.invoke) return false;
    try {
      await tauri.core.invoke('update_paragraph', { request: patch });
      return true;
    } catch (error) {
      console.warn('Feather SQLite paragraph update failed:', error);
      return false;
    }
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
    try {
      await tauri.core.invoke(command, { request });
      return true;
    } catch (error) {
      console.warn(`Feather SQLite ${command} failed:`, error);
      return false;
    }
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
    pendingWrites: () => Promise.all([workspaceWriteQueue, settingsWriteQueue])
  });
}
