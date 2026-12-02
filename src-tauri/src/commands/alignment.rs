use super::error::{CommandResult, map_result};
use crate::services::transactions::ApplyAlignmentRequest;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn record_alignment_event(
    state: State<'_, AppState>,
    chapter_id: String,
    strategy: String,
    pair_count: i64,
) -> CommandResult<()> {
    map_result(
        "alignment.record",
        state
            .workspace
            .record_alignment(&chapter_id, &strategy, pair_count),
    )
}

#[tauri::command]
pub fn apply_alignment_transaction(
    state: State<'_, AppState>,
    request: ApplyAlignmentRequest,
) -> CommandResult<()> {
    map_result(
        "alignment.apply",
        state.workspace.apply_alignment_transaction(&request),
    )
}
