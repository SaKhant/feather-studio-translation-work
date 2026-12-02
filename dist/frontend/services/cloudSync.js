/** Firebase-backed local-first workspace synchronization. */
export function createCloudSyncService({ isTauriApp, getAuthToken = async () => '' }) {
  let timer = null;
  let inFlight = Promise.resolve();
  let controller = null;
  const normalized = (config = {}) => ({
    enabled: Boolean(config.enabled),
    endpoint: String(config.endpoint || '').replace(/\/$/, ''),
    revision: String(config.revision || '')
  });
  const scopeFor = (scopeId, config = {}) => ({
    kind: String(config.scopeKind || (String(scopeId).startsWith('team-') ? 'team' : 'personal')),
    teamId: String(config.teamId || (String(scopeId).startsWith('team-') ? String(scopeId).slice(5) : ''))
  });
  const push = async (payload, scopeId, config) => {
    if (!config?.enabled) return { skipped: true };
    const cloud = globalThis.window?.featherCloud;
    if (cloud?.putWorkspace) return cloud.putWorkspace(scopeFor(scopeId, config).kind, scopeFor(scopeId, config).teamId, { payload: JSON.parse(payload) });
    const cfg = normalized(config);
    if (!cfg.endpoint || typeof fetch !== 'function') throw new Error('Firebase Cloud Storage is not ready and no compatible endpoint is configured.');
    const token = await getAuthToken(), response = await fetch(`${cfg.endpoint}/${encodeURIComponent(scopeId)}`, { method: 'PUT', headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: `Bearer ${token}` } : {}) }, body: JSON.stringify({ payload: JSON.parse(payload), revision: cfg.revision, updatedAt: new Date().toISOString() }) });
    if (!response.ok) throw new Error(`Cloud sync returned HTTP ${response.status}`);
    return response.status === 204 ? null : response.json();
  };
  const pull = async (scopeId, config) => {
    if (!config?.enabled) return { skipped: true };
    const cloud = globalThis.window?.featherCloud;
    if (cloud?.getWorkspace) return await cloud.getWorkspace(scopeFor(scopeId, config).kind, scopeFor(scopeId, config).teamId) || { notFound: true };
    const cfg = normalized(config);
    if (!cfg.endpoint || typeof fetch !== 'function') throw new Error('Firebase Cloud Storage is not ready and no compatible endpoint is configured.');
    const token = await getAuthToken(), response = await fetch(`${cfg.endpoint}/${encodeURIComponent(scopeId)}`, { headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: `Bearer ${token}` } : {}) } });
    if (response.status === 404) return { notFound: true };
    if (!response.ok) throw new Error(`Cloud sync returned HTTP ${response.status}`);
    return response.json();
  };
  const enqueue = (payload, accountId, config, onResult) => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      inFlight = inFlight.then(() => push(payload, accountId, config)).then(result => onResult?.(null, result)).catch(error => onResult?.(error, null));
    }, 800);
    return inFlight;
  };
  return Object.freeze({
    push,
    pull,
    enqueue,
    cancel: () => { clearTimeout(timer); controller?.abort(); },
    available: () => Boolean(globalThis.window?.featherCloud) || !isTauriApp() || typeof fetch === 'function'
  });
}
