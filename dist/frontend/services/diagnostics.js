/** Privacy-preserving native diagnostics bridge. Never send secrets or manuscript text. */
export function createDiagnosticsService({ isTauriApp }) {
  const invoke = async (command, args = {}) => {
    if (!isTauriApp()) return null;
    const core = window.__TAURI__?.core;
    if (!core?.invoke) return null;
    try {
      return await core.invoke(command, args);
    } catch (error) {
      console.warn(`Feather diagnostics ${command} failed:`, error);
      return null;
    }
  };
  return Object.freeze({
    record: (level, event, detail = '') => invoke('record_diagnostic', {
      level: String(level || 'info'),
      event: String(event || 'unknown'),
      detail: String(detail || '').slice(0, 500)
    }),
    status: () => invoke('diagnostics_status'),
    clear: () => invoke('clear_diagnostics')
  });
}
