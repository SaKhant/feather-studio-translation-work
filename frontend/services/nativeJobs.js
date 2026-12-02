/** Persistent job status bridge. Actual AI work remains cancellable in JS while
 * native SQLite keeps job state across a restart or update. */
export function createNativeJobPersistence({ isTauriApp }) {
  const invoke = (command, args) => {
    if (!isTauriApp() || !window.__TAURI__?.core?.invoke) return Promise.resolve(null);
    return window.__TAURI__.core.invoke(command, args).catch(error => {
      console.warn(`Feather job persistence ${command} failed:`, error);
      return null;
    });
  };
  return Object.freeze({
    start: job => invoke('start_background_job', { request: { id: job.id, kind: 'ai', label: job.label, total: job.total } }),
    update: job => invoke('update_background_job', { request: { id: job.id, status: job.status || 'running', loaded: job.loaded, total: job.total, detail: job.detail || '', error: job.error || '' } }),
    cancel: job => invoke('cancel_background_job', { id: job.id }),
    list: () => invoke('list_background_jobs')
  });
}
