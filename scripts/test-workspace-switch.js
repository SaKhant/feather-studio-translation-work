const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const html = fs.readFileSync(require('node:path').join(__dirname, '..', 'index.html'), 'utf8');
const source = html.slice(html.indexOf('async function selectWorkspaceScope('), html.indexOf('function getTranslationKindLabel('));

function harness(native = false, legacyPayload = null) {
  const state = { workspaceScope: 'local', currentUser: { uid: 'alice' }, teamWorkspaceId: '', books: [{ id: 1, title: 'Private book' }], chaptersByBook: {}, syncConfig: { enabled: false } };
  const cache = new Map(), databases = new Map(), events = [];
  let active = 'local';
  const storageId = () => state.workspaceScope === 'local' ? 'local' : state.workspaceScope === 'team' ? (state.teamWorkspaceId ? `team-${state.teamWorkspaceId}` : 'team-unselected-alice') : 'cloud-alice';
  const payload = () => JSON.stringify({ ...state, accountId: storageId() });
  const context = {
    state, workspaceSwitchInProgress: false, browserWorkspaceScopes: new Map(), STORAGE_KEY: 'workspace', latestWorkspacePayload: '',
    normalizeWorkspaceScope: value => value, workspaceScopeLabel: value => value,
    currentAccountId: () => 'alice', activeWorkspaceStorageId: storageId,
    $: () => ({ disabled: false }), page: {}, toolbar: {}, renderEditor: {}, clearTimeout,
    CloudSyncService: { cancel() {} }, flushPendingEditorInputs() {}, buildWorkspacePayload: payload,
    localStorage: { setItem: (k, v) => cache.set(k, v), getItem: k => cache.get(k) || null },
    isTauriApp: () => native, renderWorkspaceScopeUi() {}, showToast() {}, closeFloatingAi() {}, render() {}, saveSettingsData: async () => {},
    applyWorkspacePayload: raw => raw ? JSON.parse(raw) : null,
    applyStoredWorkspaceData: data => { for (const key of ['books', 'chaptersByBook', 'selected', 'assignments', 'glossary']) if (data[key] !== undefined) state[key] = data[key]; },
    ensureNativeWorkspaceScope: async id => {
      const opened = await context.WorkspaceGateway.switchWorkspaceScope(id);
      if (native && opened !== undefined && String(opened) !== String(id)) throw Error('Wrong native workspace scope');
    },
    WorkspaceGateway: {
      flush: async () => { events.push(`save:${active}`); databases.set(active, payload()); },
      switchWorkspaceScope: async id => { events.push(`open:${id}`); if (id === 'team-failure') throw Error('Unavailable'); active = id; return id; },
      readNativeWorkspace: async () => databases.get(active) || null,
      readLegacyWorkspace: async () => legacyPayload,
      writeWorkspace: async payloadText => { databases.set(active, payloadText); events.push(`recover:${active}`); return true; }
    },
    loadSavedData: () => null,
    syncWorkspaceNow: async () => {}
  };
  vm.createContext(context); vm.runInContext(source, context);
  return { state, events, cache, databases, switchTo: context.selectWorkspaceScope };
}

(async () => {
  for (const native of [false, true]) {
    const h = harness(native);
    await h.switchTo('personal-cloud');
    assert.equal(h.state.books.length, 0, 'An empty cloud workspace must not inherit local books');
    h.state.books.push({ id: 2, title: 'Cloud book' });
    await h.switchTo('team');
    assert.equal(h.state.books.length, 0, 'No selected team must show an empty list');
    await h.switchTo('team', { teamId: 'alpha' });
    h.state.books.push({ id: 3, title: 'Alpha book' });
    await h.switchTo('team', { teamId: 'beta' });
    assert.equal(h.state.books.length, 0, 'Team Beta must not inherit Team Alpha books');
    await h.switchTo('team', { teamId: 'alpha' });
    assert.equal(h.state.books[0].title, 'Alpha book');
    await h.switchTo('local');
    assert.equal(h.state.books[0].title, 'Private book');
    await h.switchTo('personal-cloud');
    assert.equal(h.state.books[0].title, 'Cloud book');
    if (native) {
      assert.deepEqual(h.events.slice(0, 2), ['save:local', 'open:cloud-alice']);
      await h.switchTo('team', { teamId: 'failure' });
      assert.equal(h.state.workspaceScope, 'personal-cloud');
      assert.equal(h.state.books[0].title, 'Cloud book', 'A failed switch restores the prior workspace');
    }
    h.state.currentUser = null;
    await h.switchTo('team');
    assert.equal(h.state.workspaceScope, 'personal-cloud', 'A blocked switch must preserve the current workspace');
  }
  const recovered = harness(true, JSON.stringify({ books: [{ id: 7, title: 'Hudson Taylor' }], chaptersByBook: {} }));
  await recovered.switchTo('personal-cloud');
  assert.equal(recovered.state.books[0].title, 'Hudson Taylor', 'Switching to Personal Cloud restores its legacy manuscript immediately');
  assert.equal(JSON.parse(recovered.databases.get('cloud-alice')).books[0].title, 'Hudson Taylor', 'Recovered Personal Cloud data persists in the cloud scope');
  const sync = html.slice(html.indexOf('async function syncWorkspaceNow('), html.indexOf('/* === PURE-JS OFFLINE DOCX'));
  let finishPull, applied = false;
  const delayed = {
    state: { workspaceScope: 'personal-cloud', currentUser: { uid: 'alice' }, syncConfig: { enabled: true } },
    workspaceSwitchInProgress: false,
    activeWorkspaceStorageId: () => delayed.state.workspaceScope === 'team' ? 'team-alpha' : 'cloud-alice',
    activeWorkspaceRemoteId: () => 'cloud-alice',
    CloudSyncService: { pull: () => new Promise(resolve => { finishPull = resolve; }) },
    applyStoredWorkspaceData: () => { applied = true; },
    saveSettingsData: async () => {}, showToast() {}
  };
  vm.createContext(delayed); vm.runInContext(sync, delayed);
  const pendingSync = delayed.syncWorkspaceNow();
  delayed.state.workspaceScope = 'team';
  finishPull({ payload: { accountId: 'cloud-alice', books: [{ title: 'Cloud book' }] } });
  assert.equal(await pendingSync, false);
  assert.equal(applied, false, 'A delayed personal cloud response must not populate a team workspace');
  assert.ok(!html.includes('pendingCloudSeed'));
  assert.doesNotMatch(html, /localStorage\.setItem\(`\$\{STORAGE_KEY\}:scope:/);
  console.log('PASS workspace isolation: browser/native, local/cloud, separate teams, missing team, failed switch and signed-out switch');
})().catch(error => { console.error(error); process.exitCode = 1; });
