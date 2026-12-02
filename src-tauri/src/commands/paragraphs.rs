use super::error::{CommandResult, map_result};
use crate::services::{paragraphs::ParagraphUpdateRequest, queries::ParagraphRow};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_paragraphs(
    state: State<'_, AppState>,
    chapter_id: String,
) -> CommandResult<Vec<ParagraphRow>> {
    map_result(
        "paragraphs.list",
        state.workspace.list_paragraphs(&chapter_id),
    )
}

#[tauri::command]
pub fn update_paragraph(
    state: State<'_, AppState>,
    request: ParagraphUpdateRequest,
) -> CommandResult<()> {
    map_result(
        "paragraphs.update",
        state.workspace.update_paragraph(&request),
    )
}
