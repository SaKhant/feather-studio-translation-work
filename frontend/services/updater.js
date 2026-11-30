export function createUpdaterService({ isTauriApp, validateUpdateMetadata = () => ({ valid: true, errors: [] }) }) {
  const createTauriUpdate = metadata => {
    const core = window.__TAURI__?.core;
    return {
      ...metadata,
      async downloadAndInstall(onEvent) {
        const channel = core?.Channel ? new core.Channel() : null;
        if (channel && onEvent) channel.onmessage = onEvent;
        const args = { rid: metadata.rid };
        if (channel) args.onEvent = channel;
        await core.invoke('plugin:updater|download_and_install', args);
      },
      async close() {
        if (core?.invoke && metadata.rid !== undefined) {
          await core.invoke('plugin:resources|close', { rid: metadata.rid });
        }
      }
    };
  };

  const check = async () => {
    if (!isTauriApp()) return null;
    const core = window.__TAURI__?.core;
    if (!core?.invoke) return null;
    const metadata = await core.invoke('plugin:updater|check', {});
    if (!metadata) return null;
    const validation = validateUpdateMetadata(metadata);
    if (!validation.valid) throw new Error(`Invalid update metadata: ${validation.errors.join('; ')}`);
    return createTauriUpdate(metadata);
  };

  const relaunch = async () => {
    const core = window.__TAURI__?.core;
    if (!core?.invoke) throw new Error('Tauri process plugin is unavailable.');
    return core.invoke('plugin:process|restart');
  };

  return Object.freeze({ createTauriUpdate, check, relaunch });
}
