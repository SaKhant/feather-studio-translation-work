use crate::repositories::models::AccountScopeRequest;
use crate::services::backups;
use crate::sqlite::{SqliteRepository, SqliteStatus};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

fn backup_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.bak", path.to_string_lossy()))
}

fn atomic_write_json(path: &Path, content: &str) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(content)
        .map_err(|e| format!("Refusing to save invalid JSON: {}", e))?;
    let parent = path
        .parent()
        .ok_or_else(|| "JSON file has no parent directory".to_string())?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("feather-data.json");
    let temp_path = parent.join(format!(".{}.tmp", file_name));
    fs::write(&temp_path, content).map_err(|e| e.to_string())?;
    OpenOptions::new()
        .read(true)
        .open(&temp_path)
        .and_then(|file| file.sync_all())
        .map_err(|e| e.to_string())?;

    let backup = backup_path(path);
    if path.exists() {
        fs::copy(path, &backup).map_err(|e| e.to_string())?;
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    if let Err(error) = fs::rename(&temp_path, path) {
        if !path.exists() && backup.exists() {
            let _ = fs::copy(&backup, path);
        }
        let _ = fs::remove_file(&temp_path);
        return Err(error.to_string());
    }
    Ok(())
}

fn read_json_with_backup(path: &Path) -> Result<String, String> {
    let backup = backup_path(path);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("feather-data.json");
    let temp = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(".{}.tmp", file_name));
    let candidates = [path, temp.as_path(), backup.as_path()]
        .into_iter()
        .filter_map(|candidate| {
            let content = fs::read_to_string(candidate).ok()?;
            serde_json::from_str::<serde_json::Value>(&content).ok()?;
            let saved_at = serde_json::from_str::<serde_json::Value>(&content)
                .ok()
                .and_then(|value| {
                    value
                        .get("savedAt")
                        .and_then(|saved| saved.as_str())
                        .map(str::to_owned)
                });
            Some((candidate, content, saved_at))
        })
        .collect::<Vec<_>>();

    if candidates.is_empty() {
        return if path.exists() || temp.exists() || backup.exists() {
            Err("No valid JSON workspace or settings snapshot exists".to_string())
        } else {
            Ok(String::new())
        };
    }

    let newest = candidates
        .iter()
        .filter(|(_, _, saved_at)| saved_at.is_some())
        .max_by(|left, right| left.2.cmp(&right.2))
        .or_else(|| {
            candidates
                .iter()
                .find(|(candidate, _, _)| *candidate == path)
        })
        .unwrap_or(&candidates[0]);
    if newest.0 == temp.as_path() {
        eprintln!(
            "Feather storage recovered newer JSON from temporary snapshot: {}",
            temp.display()
        );
    }
    Ok(newest.1.clone())
}

pub struct JsonRepository {
    path: PathBuf,
}

impl JsonRepository {
    fn new(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        Ok(Self { path })
    }

    fn load(&self) -> Result<String, String> {
        read_json_with_backup(&self.path)
    }

    fn save(&self, content: &str) -> Result<String, String> {
        atomic_write_json(&self.path, content)?;
        Ok(self.path.to_string_lossy().to_string())
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

pub struct WorkspaceRepository {
    json: JsonRepository,
    sqlite: SqliteRepository,
}

impl WorkspaceRepository {
    pub fn for_app(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        Ok(Self {
            json: JsonRepository::new(dir.join("feather-workspace.json"))?,
            sqlite: SqliteRepository::for_app(app)?,
        })
    }

    pub fn load(&self) -> Result<String, String> {
        match self.sqlite.load_payload() {
            Ok(Some(content)) if !content.trim().is_empty() => Ok(content),
            Ok(_) => self.load_json_and_migrate(),
            Err(sqlite_error) => match self.load_json_and_migrate() {
                Ok(content) if !content.trim().is_empty() => {
                    eprintln!(
                        "Feather SQLite workspace recovery used JSON mirror: {}",
                        sqlite_error
                    );
                    Ok(content)
                }
                Ok(_) => Err(sqlite_error),
                Err(json_error) => Err(format!(
                    "SQLite workspace load failed: {}; JSON mirror load failed: {}",
                    sqlite_error, json_error
                )),
            },
        }
    }

    pub fn switch_scope(&self, request: &AccountScopeRequest) -> Result<String, String> {
        self.sqlite.switch_scope(request)
    }

    pub fn save(&self, content: &str) -> Result<String, String> {
        // SQLite is the authoritative workspace store. The JSON file is an
        // atomic mirror used for recovery, migration, and portable backups.
        self.sqlite.sync_workspace(content)?;
        if let Err(error) = self.json.save(content) {
            eprintln!(
                "Feather JSON recovery mirror write failed after SQLite save: {}",
                error
            );
        }
        if let Some(parent) = self.json.path().parent() {
            let seconds = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if let Err(error) = backups::write_rolling_snapshot(parent, content, seconds / 300, 5) {
                eprintln!("Feather rolling snapshot write failed: {}", error);
            }
        }
        Ok(self.json.path().to_string_lossy().to_string())
    }

    fn load_json_and_migrate(&self) -> Result<String, String> {
        let content = self.json.load()?;
        if content.trim().is_empty() {
            return Ok(content);
        }
        let scope = self.sqlite.status().scope_id;
        let document: serde_json::Value = serde_json::from_str(&content)
            .map_err(|error| format!("Workspace JSON is invalid: {}", error))?;
        let stored_scope = document
            .get("accountId")
            .and_then(|value| value.as_str())
            .unwrap_or("local");
        if stored_scope != scope {
            return Ok(String::new());
        }

        // Existing installations may only have feather-workspace.json. Bring
        // that data into SQLite before returning it to the frontend.
        if let Err(error) = self.sqlite.sync_workspace(&content) {
            match self.sqlite.recover_from_payload(&content) {
                Ok(quarantine) => eprintln!(
                    "Feather SQLite workspace recovered from JSON after migration failure (old database: {}): {}",
                    quarantine, error
                ),
                Err(recovery_error) => eprintln!(
                    "Feather SQLite workspace migration deferred: {}; recovery rebuild failed: {}",
                    error, recovery_error
                ),
            }
        }
        Ok(content)
    }

    pub fn status(&self) -> StorageStatus {
        StorageStatus::from_paths(self.json.path(), self.sqlite.status())
    }

    pub fn integrity_check(&self) -> Result<String, String> {
        self.sqlite.integrity_check()
    }

    pub fn list_revisions(
        &self,
    ) -> Result<Vec<crate::services::queries::WorkspaceRevisionRow>, String> {
        self.sqlite.list_revisions()
    }

    pub fn load_revision(&self, revision_id: i64) -> Result<Option<String>, String> {
        self.sqlite.load_revision(revision_id)
    }

    pub fn start_job(
        &self,
        request: &crate::repositories::models::StartJobRequest,
    ) -> Result<crate::services::queries::BackgroundJobRow, String> {
        self.sqlite.start_job(request)
    }

    pub fn update_job(
        &self,
        request: &crate::repositories::models::UpdateJobRequest,
    ) -> Result<crate::services::queries::BackgroundJobRow, String> {
        self.sqlite.update_job(request)
    }

    pub fn cancel_job(&self, id: &str) -> Result<bool, String> {
        self.sqlite.cancel_job(id)
    }

    pub fn list_jobs(&self) -> Result<Vec<crate::services::queries::BackgroundJobRow>, String> {
        self.sqlite.list_jobs()
    }

    pub fn rebuild_database_from_json(&self, content: &str) -> Result<String, String> {
        self.sqlite.recover_from_payload(content)
    }

    pub fn purge_deleted(&self) -> Result<u64, String> {
        self.sqlite.purge_deleted()
    }

    pub fn record_import(
        &self,
        source_kind: &str,
        source_name: &str,
        chapter_count: i64,
        paragraph_count: i64,
    ) -> Result<(), String> {
        self.sqlite
            .record_import(source_kind, source_name, chapter_count, paragraph_count)
    }

    pub fn record_alignment(
        &self,
        chapter_id: &str,
        strategy: &str,
        pair_count: i64,
    ) -> Result<(), String> {
        self.sqlite
            .record_alignment(chapter_id, strategy, pair_count)
    }

    pub fn list_books(&self) -> Result<Vec<crate::services::queries::BookRow>, String> {
        self.sqlite.list_books()
    }

    pub fn create_book(
        &self,
        request: &crate::repositories::models::CreateBookRequest,
    ) -> Result<crate::services::queries::BookRow, String> {
        self.sqlite.create_book(request)
    }

    pub fn update_book(
        &self,
        request: &crate::repositories::models::UpdateBookRequest,
    ) -> Result<crate::services::queries::BookRow, String> {
        self.sqlite.update_book(request)
    }

    pub fn delete_book(&self, book_id: &str) -> Result<(), String> {
        self.sqlite.delete_book(book_id)
    }

    pub fn list_chapters(
        &self,
        book_id: &str,
    ) -> Result<Vec<crate::services::queries::ChapterRow>, String> {
        self.sqlite.list_chapters(book_id)
    }

    pub fn create_chapter(
        &self,
        request: &crate::repositories::models::CreateChapterRequest,
    ) -> Result<crate::services::queries::ChapterRow, String> {
        self.sqlite.create_chapter(request)
    }

    pub fn delete_chapter(&self, book_id: &str, chapter_id: &str) -> Result<(), String> {
        self.sqlite.delete_chapter(book_id, chapter_id)
    }

    pub fn update_chapter(
        &self,
        request: &crate::repositories::models::UpdateChapterRequest,
    ) -> Result<(), String> {
        self.sqlite.update_chapter(request)
    }

    pub fn list_paragraphs(
        &self,
        chapter_id: &str,
    ) -> Result<Vec<crate::services::queries::ParagraphRow>, String> {
        self.sqlite.list_paragraphs(chapter_id)
    }

    pub fn update_paragraph(
        &self,
        request: &crate::services::paragraphs::ParagraphUpdateRequest,
    ) -> Result<(), String> {
        self.sqlite.update_paragraph(request)
    }

    pub fn save_chapter_transaction(
        &self,
        request: &crate::services::transactions::SaveChapterRequest,
    ) -> Result<(), String> {
        self.sqlite.save_chapter_transaction(request)
    }

    pub fn import_chapters_transaction(
        &self,
        request: &crate::services::transactions::ImportChaptersRequest,
    ) -> Result<(), String> {
        self.sqlite.import_chapters_transaction(request)
    }

    pub fn apply_alignment_transaction(
        &self,
        request: &crate::services::transactions::ApplyAlignmentRequest,
    ) -> Result<(), String> {
        self.sqlite.apply_alignment_transaction(request)
    }
}

pub struct SettingsRepository {
    json: JsonRepository,
}

impl SettingsRepository {
    pub fn for_app(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        Ok(Self {
            json: JsonRepository::new(dir.join("feather-settings.json"))?,
        })
    }

    pub fn load(&self) -> Result<String, String> {
        self.json.load()
    }

    pub fn save(&self, content: &str) -> Result<String, String> {
        self.json.save(content)
    }
}

#[derive(Debug, Serialize)]
pub struct StorageStatus {
    pub workspace_path: String,
    pub workspace_exists: bool,
    pub workspace_backup_path: String,
    pub workspace_backup_exists: bool,
    pub sqlite_path: String,
    pub scope_id: String,
    pub sqlite_exists: bool,
}

impl StorageStatus {
    fn from_paths(path: &Path, sqlite: SqliteStatus) -> Self {
        let backup = backup_path(path);
        Self {
            workspace_path: path.to_string_lossy().to_string(),
            workspace_exists: path.exists(),
            workspace_backup_path: backup.to_string_lossy().to_string(),
            workspace_backup_exists: backup.exists(),
            sqlite_path: sqlite.path,
            scope_id: sqlite.scope_id,
            sqlite_exists: sqlite.exists,
        }
    }
}

pub fn load_legacy_workspace(app: &AppHandle) -> Result<String, String> {
    // Prefer the newest valid non-empty recovery snapshot. Older versions
    // wrote their workspace under app_data_dir before scoped SQLite existed.
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let snapshots = data_dir.join("snapshots");
    if let Ok(entries) = fs::read_dir(&snapshots) {
        let mut candidates = entries.flatten().filter_map(|entry| {
            let path = entry.path();
            if !path.file_name()?.to_str()?.starts_with("feather-snap-")
                || path.extension()?.to_str()? != "json" { return None; }
            let content = fs::read_to_string(&path).ok()?;
            let value: serde_json::Value = serde_json::from_str(&content).ok()?;
            if value.get("books")?.as_array()?.is_empty() { return None; }
            Some((value.get("savedAt")?.as_str()?.to_owned(), content))
        }).collect::<Vec<_>>();
        candidates.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, content)) = candidates.into_iter().next() { return Ok(content); }
    }
    let original = data_dir.join("feather-workspace.json");
    if original.exists() { return fs::read_to_string(original).map_err(|e| e.to_string()); }
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let path = dir.join("feather-workspace.json");
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).map_err(|e| e.to_string())
}

pub fn save_backup_to_drive(filename: &str, content: &str) -> Result<String, String> {
    backups::write_to_drive(filename, content)
}
