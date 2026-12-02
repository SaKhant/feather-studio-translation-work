/**
 * Stable frontend boundary for workspace persistence.
 *
 * Rendering code should use this facade instead of knowing whether the native
 * implementation is SQLite, a JSON recovery mirror, or browser storage.
 * The facade deliberately exposes workspace operations only; settings and
 * updater concerns stay in their own services.
 */
const REQUIRED_OPERATIONS = [
  'buildWorkspace',
  'buildSettings',
  'readBrowser',
  'readWorkspace',
  'readSettings',
  'readLegacyWorkspace',
  'switchWorkspaceScope',
  'workspaceStorageStatus',
  'listWorkspaceRevisions',
  'loadWorkspaceRevision',
  'writeWorkspace',
  'writeSettings',
  'updateParagraph',
  'createBook',
  'updateBook',
  'deleteBook',
  'createChapter',
  'updateChapter',
  'deleteChapter',
  'saveSecret',
  'loadSecret',
  'deleteSecret',
  'saveChapterTransaction',
  'importChaptersTransaction',
  'applyAlignmentTransaction',
  'hydrate',
  'flush'
];

export function createWorkspaceGateway(storage) {
  const missing = REQUIRED_OPERATIONS.filter(operation => typeof storage?.[operation] !== 'function');
  if (missing.length) throw new Error(`Workspace gateway is missing operations: ${missing.join(', ')}`);

  const call = operation => (...args) => storage[operation](...args);
  return Object.freeze({
    buildWorkspace: call('buildWorkspace'),
    buildSettings: call('buildSettings'),
    readBrowserWorkspace: call('readBrowser'),
    readNativeWorkspace: call('readWorkspace'),
    readNativeSettings: call('readSettings'),
    readLegacyWorkspace: call('readLegacyWorkspace'),
    switchWorkspaceScope: call('switchWorkspaceScope'),
    workspaceStorageStatus: call('workspaceStorageStatus'),
    listWorkspaceRevisions: call('listWorkspaceRevisions'),
    loadWorkspaceRevision: call('loadWorkspaceRevision'),
    writeWorkspace: call('writeWorkspace'),
    writeSettings: call('writeSettings'),
    updateParagraph: call('updateParagraph'),
    createBook: call('createBook'),
    updateBook: call('updateBook'),
    deleteBook: call('deleteBook'),
    createChapter: call('createChapter'),
    updateChapter: call('updateChapter'),
    deleteChapter: call('deleteChapter'),
    saveSecret: call('saveSecret'),
    loadSecret: call('loadSecret'),
    deleteSecret: call('deleteSecret'),
    saveChapter: call('saveChapterTransaction'),
    importChapters: call('importChaptersTransaction'),
    applyAlignment: call('applyAlignmentTransaction'),
    hydrate: call('hydrate'),
    flush: call('flush')
  });
}
