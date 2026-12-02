use super::error::{CommandResult, map_result};
use crate::repositories::models::AccountScopeRequest;
use crate::state::AppState;
use crate::storage::{StorageStatus, load_legacy_workspace};
use tauri::State;

#[tauri::command]
pub fn save_workspace_json(state: State<'_, AppState>, content: String) -> CommandResult<String> {
    map_result("workspace.save", state.workspace.save(&content))
}

#[tauri::command]
pub fn load_workspace_json(state: State<'_, AppState>) -> CommandResult<String> {
    map_result("workspace.load", state.workspace.load())
}

#[tauri::command]
pub fn load_legacy_workspace_json(state: State<'_, AppState>) -> CommandResult<String> {
    map_result("workspace.load_legacy", load_legacy_workspace(&state.app))
}

#[tauri::command]
pub fn save_settings_json(state: State<'_, AppState>, content: String) -> CommandResult<String> {
    map_result("settings.save", state.settings.save(&content))
}

#[tauri::command]
pub fn load_settings_json(state: State<'_, AppState>) -> CommandResult<String> {
    map_result("settings.load", state.settings.load())
}

#[tauri::command]
pub fn workspace_storage_status(state: State<'_, AppState>) -> CommandResult<StorageStatus> {
    Ok(state.workspace.status())
}

#[tauri::command]
pub fn switch_workspace_scope(
    state: State<'_, AppState>,
    request: AccountScopeRequest,
) -> CommandResult<String> {
    map_result(
        "workspace.switch_scope",
        state.workspace.switch_scope(&request),
    )
}
