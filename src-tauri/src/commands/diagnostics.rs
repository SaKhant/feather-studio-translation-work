use super::error::{CommandResult, map_result};
use crate::services::diagnostics::{self, DiagnosticsStatus};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn diagnostics_status(state: State<'_, AppState>) -> CommandResult<DiagnosticsStatus> {
    map_result("diagnostics.status", diagnostics::status(&state.app))
}

#[tauri::command]
pub fn record_diagnostic(
    state: State<'_, AppState>,
    level: String,
    event: String,
    detail: String,
) -> CommandResult<()> {
    map_result(
        "diagnostics.record",
        diagnostics::record(&state.app, &level, &event, &detail),
    )
}

#[tauri::command]
pub fn clear_diagnostics(state: State<'_, AppState>) -> CommandResult<()> {
    map_result("diagnostics.clear", diagnostics::clear(&state.app))
}
