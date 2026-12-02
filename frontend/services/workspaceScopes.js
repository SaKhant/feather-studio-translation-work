/** Workspace scope metadata for the compact Feather workspace picker. */
export const WORKSPACE_SCOPES = Object.freeze([
  { id: 'local', label: 'Local Workspace', description: 'Saved on this device' },
  { id: 'personal-cloud', label: 'Personal Cloud Workspace', description: 'Your private synced workspace' },
  { id: 'team', label: 'Team Projects', description: 'Shared team project space' }
]);

export function normalizeWorkspaceScope(value) {
  const id = String(value || 'local');
  return WORKSPACE_SCOPES.some(scope => scope.id === id) ? id : 'local';
}

export function workspaceScopeLabel(value) {
  return WORKSPACE_SCOPES.find(scope => scope.id === normalizeWorkspaceScope(value))?.label || 'Local Workspace';
}
