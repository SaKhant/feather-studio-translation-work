mod commands;
mod services;
mod sqlite;
mod state;
mod storage;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let state = state::AppState::for_app(app.handle()).map_err(std::io::Error::other)?;
            app.manage(state);
            Ok(())
        });

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::save_workspace_json,
            commands::load_workspace_json,
            commands::load_legacy_workspace_json,
            commands::save_settings_json,
            commands::load_settings_json,
            commands::workspace_storage_status,
            commands::record_import_event,
            commands::record_alignment_event,
            commands::list_books,
            commands::list_chapters,
            commands::list_paragraphs,
            commands::update_paragraph,
            commands::save_chapter_transaction,
            commands::import_chapters_transaction,
            commands::apply_alignment_transaction,
            commands::save_backup_to_drive
        ])
        .run(tauri::generate_context!())
        .expect("error while running Feather Studio");
}
