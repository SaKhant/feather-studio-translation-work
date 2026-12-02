use super::error::{CommandResult, map_result};
use crate::repositories::models::{
    CreateChapterRequest, DeleteChapterRequest, UpdateChapterRequest,
};
use crate::services::{queries::ChapterRow, transactions::SaveChapterRequest};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_chapters(
    state: State<'_, AppState>,
    book_id: String,
) -> CommandResult<Vec<ChapterRow>> {
    map_result("chapters.list", state.workspace.list_chapters(&book_id))
}

#[tauri::command]
pub fn create_chapter(
    state: State<'_, AppState>,
    request: CreateChapterRequest,
) -> CommandResult<ChapterRow> {
    map_result("chapters.create", state.workspace.create_chapter(&request))
}

#[tauri::command]
pub fn delete_chapter(
    state: State<'_, AppState>,
    request: DeleteChapterRequest,
) -> CommandResult<()> {
    map_result(
        "chapters.delete",
        state
            .workspace
            .delete_chapter(&request.book_id, &request.chapter_id),
    )
}

#[tauri::command]
pub fn update_chapter(
    state: State<'_, AppState>,
    request: UpdateChapterRequest,
) -> CommandResult<()> {
    map_result("chapters.update", state.workspace.update_chapter(&request))
}

#[tauri::command]
pub fn save_chapter_transaction(
    state: State<'_, AppState>,
    request: SaveChapterRequest,
) -> CommandResult<()> {
    map_result(
        "chapters.save_transaction",
        state.workspace.save_chapter_transaction(&request),
    )
}
