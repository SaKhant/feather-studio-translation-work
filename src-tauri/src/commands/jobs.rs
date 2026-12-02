use super::error::{CommandResult, map_result};
use crate::repositories::models::{StartJobRequest, UpdateJobRequest};
use crate::services::queries::BackgroundJobRow;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn start_background_job(
    state: State<'_, AppState>,
    request: StartJobRequest,
) -> CommandResult<BackgroundJobRow> {
    map_result("jobs.start", state.workspace.start_job(&request))
}

#[tauri::command]
pub fn update_background_job(
    state: State<'_, AppState>,
    request: UpdateJobRequest,
) -> CommandResult<BackgroundJobRow> {
    map_result("jobs.update", state.workspace.update_job(&request))
}

#[tauri::command]
pub fn cancel_background_job(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    map_result("jobs.cancel", state.workspace.cancel_job(&id))
}

#[tauri::command]
pub fn list_background_jobs(state: State<'_, AppState>) -> CommandResult<Vec<BackgroundJobRow>> {
    map_result("jobs.list", state.workspace.list_jobs())
}
