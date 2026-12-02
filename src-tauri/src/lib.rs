mod commands;
mod repositories;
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
            commands::workspace::save_workspace_json,
            commands::workspace::load_workspace_json,
            commands::workspace::load_legacy_workspace_json,
            commands::workspace::save_settings_json,
            commands::workspace::load_settings_json,
            commands::workspace::workspace_storage_status,
            commands::workspace::switch_workspace_scope,
            commands::diagnostics::diagnostics_status,
            commands::diagnostics::record_diagnostic,
            commands::diagnostics::clear_diagnostics,
            commands::jobs::start_background_job,
            commands::jobs::update_background_job,
            commands::jobs::cancel_background_job,
            commands::jobs::list_background_jobs,
            commands::imports::record_import_event,
            commands::alignment::record_alignment_event,
            commands::books::list_books,
            commands::books::create_book,
            commands::books::update_book,
            commands::books::delete_book,
            commands::chapters::list_chapters,
            commands::chapters::create_chapter,
            commands::chapters::delete_chapter,
            commands::chapters::update_chapter,
            commands::paragraphs::list_paragraphs,
            commands::paragraphs::update_paragraph,
            commands::secrets::save_secret,
            commands::secrets::load_secret,
            commands::secrets::delete_secret,
            commands::chapters::save_chapter_transaction,
            commands::imports::import_chapters_transaction,
            commands::alignment::apply_alignment_transaction,
            commands::backups::save_backup_to_drive,
            commands::backups::database_integrity_check,
            commands::backups::rebuild_database_from_json,
            commands::backups::purge_deleted_records,
            commands::backups::list_workspace_revisions,
            commands::backups::load_workspace_revision
        ])
        .run(tauri::generate_context!())
        .expect("error while running Feather Studio");
}
