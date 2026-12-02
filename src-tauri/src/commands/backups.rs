use super::error::{CommandResult, map_result};
use crate::services::queries::WorkspaceRevisionRow;
use crate::state::AppState;
use crate::storage::save_backup_to_drive as write_backup_to_drive;
use tauri::State;

#[tauri::command]
pub fn save_backup_to_drive(filename: String, content: String) -> CommandResult<String> {
    map_result(
        "backups.save_to_drive",
        write_backup_to_drive(&filename, &content),
    )
}

#[tauri::command]
pub fn database_integrity_check(state: State<'_, AppState>) -> CommandResult<String> {
    map_result(
        "database.integrity_check",
        state.workspace.integrity_check(),
    )
}

#[tauri::command]
pub fn rebuild_database_from_json(
    state: State<'_, AppState>,
    content: String,
) -> CommandResult<String> {
    map_result(
        "database.rebuild_from_json",
        state.workspace.rebuild_database_from_json(&content),
    )
}

#[tauri::command]
pub fn purge_deleted_records(state: State<'_, AppState>) -> CommandResult<u64> {
    map_result("database.purge_deleted", state.workspace.purge_deleted())
}

#[tauri::command]
pub fn list_workspace_revisions(
    state: State<'_, AppState>,
) -> CommandResult<Vec<WorkspaceRevisionRow>> {
    map_result("database.list_revisions", state.workspace.list_revisions())
}

#[tauri::command]
pub fn load_workspace_revision(
    state: State<'_, AppState>,
    revision_id: i64,
) -> CommandResult<Option<String>> {
    map_result(
        "database.load_revision",
        state.workspace.load_revision(revision_id),
    )
}
