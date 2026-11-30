use crate::state::AppState;
use crate::storage::{
    StorageStatus, load_legacy_workspace, save_backup_to_drive as write_backup_to_drive,
};
use tauri::State;

#[tauri::command]
pub fn save_workspace_json(state: State<'_, AppState>, content: String) -> Result<String, String> {
    state.workspace.save(&content)
}

#[tauri::command]
pub fn load_workspace_json(state: State<'_, AppState>) -> Result<String, String> {
    state.workspace.load()
}

#[tauri::command]
pub fn load_legacy_workspace_json(state: State<'_, AppState>) -> Result<String, String> {
    load_legacy_workspace(&state.app)
}

#[tauri::command]
pub fn save_settings_json(state: State<'_, AppState>, content: String) -> Result<String, String> {
    state.settings.save(&content)
}

#[tauri::command]
pub fn load_settings_json(state: State<'_, AppState>) -> Result<String, String> {
    state.settings.load()
}

#[tauri::command]
pub fn workspace_storage_status(state: State<'_, AppState>) -> Result<StorageStatus, String> {
    Ok(state.workspace.status())
}

#[tauri::command]
pub fn record_import_event(
    state: State<'_, AppState>,
    source_kind: String,
    source_name: String,
    chapter_count: i64,
    paragraph_count: i64,
) -> Result<(), String> {
    state
        .workspace
        .record_import(&source_kind, &source_name, chapter_count, paragraph_count)
}

#[tauri::command]
pub fn record_alignment_event(
    state: State<'_, AppState>,
    chapter_id: String,
    strategy: String,
    pair_count: i64,
) -> Result<(), String> {
    state
        .workspace
        .record_alignment(&chapter_id, &strategy, pair_count)
}

#[tauri::command]
pub fn list_books(
    state: State<'_, AppState>,
) -> Result<Vec<crate::services::queries::BookRow>, String> {
    state.workspace.list_books()
}

#[tauri::command]
pub fn list_chapters(
    state: State<'_, AppState>,
    book_id: String,
) -> Result<Vec<crate::services::queries::ChapterRow>, String> {
    state.workspace.list_chapters(&book_id)
}

#[tauri::command]
pub fn list_paragraphs(
    state: State<'_, AppState>,
    chapter_id: String,
) -> Result<Vec<crate::services::queries::ParagraphRow>, String> {
    state.workspace.list_paragraphs(&chapter_id)
}

#[tauri::command]
pub fn update_paragraph(
    state: State<'_, AppState>,
    request: crate::services::paragraphs::ParagraphUpdateRequest,
) -> Result<(), String> {
    state.workspace.update_paragraph(&request)
}

#[tauri::command]
pub fn save_chapter_transaction(
    state: State<'_, AppState>,
    request: crate::services::transactions::SaveChapterRequest,
) -> Result<(), String> {
    state.workspace.save_chapter_transaction(&request)
}

#[tauri::command]
pub fn import_chapters_transaction(
    state: State<'_, AppState>,
    request: crate::services::transactions::ImportChaptersRequest,
) -> Result<(), String> {
    state.workspace.import_chapters_transaction(&request)
}

#[tauri::command]
pub fn apply_alignment_transaction(
    state: State<'_, AppState>,
    request: crate::services::transactions::ApplyAlignmentRequest,
) -> Result<(), String> {
    state.workspace.apply_alignment_transaction(&request)
}

#[tauri::command]
pub fn save_backup_to_drive(filename: String, content: String) -> Result<String, String> {
    write_backup_to_drive(&filename, &content)
}
