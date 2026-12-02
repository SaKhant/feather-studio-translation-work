use super::error::{CommandResult, map_result};
use crate::services::transactions::ImportChaptersRequest;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn record_import_event(
    state: State<'_, AppState>,
    source_kind: String,
    source_name: String,
    chapter_count: i64,
    paragraph_count: i64,
) -> CommandResult<()> {
    map_result(
        "imports.record",
        state
            .workspace
            .record_import(&source_kind, &source_name, chapter_count, paragraph_count),
    )
}

#[tauri::command]
pub fn import_chapters_transaction(
    state: State<'_, AppState>,
    request: ImportChaptersRequest,
) -> CommandResult<()> {
    map_result(
        "imports.commit",
        state.workspace.import_chapters_transaction(&request),
    )
}
