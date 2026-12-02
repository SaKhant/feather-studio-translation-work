use super::error::{CommandResult, map_result};
use crate::repositories::models::{CreateBookRequest, DeleteBookRequest, UpdateBookRequest};
use crate::services::queries::BookRow;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_books(state: State<'_, AppState>) -> CommandResult<Vec<BookRow>> {
    map_result("books.list", state.workspace.list_books())
}

#[tauri::command]
pub fn create_book(
    state: State<'_, AppState>,
    request: CreateBookRequest,
) -> CommandResult<BookRow> {
    map_result("books.create", state.workspace.create_book(&request))
}

#[tauri::command]
pub fn update_book(
    state: State<'_, AppState>,
    request: UpdateBookRequest,
) -> CommandResult<BookRow> {
    map_result("books.update", state.workspace.update_book(&request))
}

#[tauri::command]
pub fn delete_book(state: State<'_, AppState>, request: DeleteBookRequest) -> CommandResult<()> {
    map_result(
        "books.delete",
        state.workspace.delete_book(&request.book_id),
    )
}
