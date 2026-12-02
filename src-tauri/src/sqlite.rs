use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

use crate::repositories::models::{
    AccountScopeRequest, CreateBookRequest, CreateChapterRequest, StartJobRequest,
    UpdateBookRequest, UpdateChapterRequest, UpdateJobRequest,
};
use crate::repositories::{
    alignment::AlignmentRepository, audit::AuditRepository, books::BookRepository,
    chapters::ChapterRepository, imports::ImportRepository, paragraphs::ParagraphRepository,
    workspace::WorkspaceDocumentRepository,
};
use crate::services::{migrations, paragraphs, queries, transactions};

pub struct SqliteRepository {
    root: PathBuf,
    scope: Arc<RwLock<String>>,
}

impl SqliteRepository {
    pub fn for_app(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self {
            root: dir,
            scope: Arc::new(RwLock::new("local".to_string())),
        })
    }

    fn validate_scope(scope: &str) -> Result<String, String> {
        let scope = scope.trim();
        if scope.is_empty() || scope.len() > 160 {
            return Err("Account scope must contain 1-160 characters".to_string());
        }
        if !scope
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-@".contains(character))
        {
            return Err("Account scope contains unsupported characters".to_string());
        }
        Ok(scope.to_string())
    }

    fn current_scope(&self) -> String {
        self.scope
            .read()
            .map(|scope| scope.clone())
            .unwrap_or_else(|_| "local".to_string())
    }

    fn path(&self) -> PathBuf {
        let scope = self.current_scope();
        if scope == "local" {
            self.root.join("feather-workspace.db")
        } else {
            self.root.join(format!("feather-workspace-{}.db", scope))
        }
    }

    pub fn switch_scope(&self, request: &AccountScopeRequest) -> Result<String, String> {
        let scope = Self::validate_scope(&request.account_id)?;
        let path = if scope == "local" {
            self.root.join("feather-workspace.db")
        } else {
            self.root.join(format!("feather-workspace-{}.db", scope))
        };
        let connection = Connection::open(path).map_err(|error| error.to_string())?;
        Self::initialize(&connection)?;
        let now = unix_timestamp();
        connection
            .execute(
                "INSERT INTO workspace_scopes (scope_id, created_at, last_opened_at) VALUES (?1, ?2, ?2) ON CONFLICT(scope_id) DO UPDATE SET last_opened_at=excluded.last_opened_at",
                params![scope, now],
            )
            .map_err(|error| error.to_string())?;
        *self
            .scope
            .write()
            .map_err(|_| "Account scope lock is poisoned".to_string())? = scope.clone();
        Ok(scope)
    }

    fn connect(&self) -> Result<Connection, String> {
        Connection::open(self.path()).map_err(|e| e.to_string())
    }

    fn initialize(connection: &Connection) -> Result<(), String> {
        migrations::run(connection)
    }

    pub fn sync_workspace(&self, content: &str) -> Result<(), String> {
        let document: Value = serde_json::from_str(content)
            .map_err(|e| format!("Cannot index invalid workspace JSON: {}", e))?;
        let document_scope = text_value(document.get("accountId"));
        let active_scope = self.current_scope();
        if (active_scope == "local" && !document_scope.is_empty() && document_scope != "local")
            || (active_scope != "local" && document_scope != active_scope)
        {
            return Err(format!(
                "Workspace belongs to account scope '{}', but '{}' is active",
                if document_scope.is_empty() {
                    "local"
                } else {
                    &document_scope
                },
                active_scope
            ));
        }
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|e| e.to_string())?;
        let synced_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);

        WorkspaceDocumentRepository::new(&transaction).replace_payload(content, synced_at)?;
        ParagraphRepository::new(&transaction).clear()?;
        ChapterRepository::new(&transaction).clear()?;
        BookRepository::new(&transaction).clear()?;

        let chapters_by_book = document.get("chaptersByBook").and_then(Value::as_object);
        if let Some(books) = document.get("books").and_then(Value::as_array) {
            for (book_index, book) in books.iter().enumerate() {
                let book_id = stable_id(book.get("id"), "book", book_index);
                BookRepository::new(&transaction).insert(
                    &book_id,
                    &text_value(book.get("title")),
                    &text_value(book.get("author")),
                    &text_value(book.get("status")),
                    &text_value(book.get("updated")),
                    &json_text(book),
                )?;

                let chapters = chapters_by_book
                    .and_then(|all| all.get(&book_id))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for (chapter_index, chapter) in chapters.iter().enumerate() {
                    let chapter_id = stable_id(chapter.get("id"), "chapter", chapter_index);
                    ChapterRepository::new(&transaction).insert(
                        &chapter_id,
                        &book_id,
                        &text_value(chapter.get("title")),
                        number_value(chapter.get("manuscriptOrder"), chapter_index as i64),
                        &json_text(chapter),
                    )?;
                    if let Some(items) = chapter.get("items").and_then(Value::as_array) {
                        for (paragraph_index, paragraph) in items.iter().enumerate() {
                            let paragraph_id = stable_id(
                                paragraph.get("id"),
                                &format!("{}-paragraph", chapter_id),
                                paragraph_index,
                            );
                            let english = text_value(paragraph.get("en"));
                            let burmese = text_value(paragraph.get("my"));
                            let note = text_value(paragraph.get("note"));
                            let footnote = text_value(paragraph.get("footnote"));
                            let review_status = text_value(paragraph.get("reviewStatus"));
                            let raw_json = json_text(paragraph);
                            let paragraph_record = paragraphs::ParagraphRecord {
                                id: &paragraph_id,
                                chapter_id: &chapter_id,
                                paragraph_order: paragraph_index as i64,
                                english: &english,
                                burmese: &burmese,
                                note: &note,
                                footnote: &footnote,
                                review_status: &review_status,
                                raw_json: &raw_json,
                            };
                            ParagraphRepository::new(&transaction).insert(&paragraph_record)?;
                        }
                    }
                    AlignmentRepository::new(&transaction).record(
                        &chapter_id,
                        "workspace-sync",
                        chapter
                            .get("items")
                            .and_then(Value::as_array)
                            .map_or(0, |items| items.len() as i64),
                        synced_at,
                    )?;
                }
            }
        }
        transaction.commit().map_err(|e| e.to_string())
    }

    /// Quarantine an unreadable database and rebuild it from the validated
    /// JSON recovery payload. The old file remains recoverable beside the new
    /// database if the rebuild succeeds.
    pub fn recover_from_payload(&self, content: &str) -> Result<String, String> {
        let path = self.path();
        let quarantine = PathBuf::from(format!(
            "{}.recovery-{}.bak",
            path.to_string_lossy(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0)
        ));
        if path.exists() {
            std::fs::rename(&path, &quarantine).map_err(|error| error.to_string())?;
        }
        match self.sync_workspace(content) {
            Ok(()) => Ok(quarantine.to_string_lossy().to_string()),
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                if quarantine.exists() {
                    let _ = std::fs::rename(&quarantine, &path);
                }
                Err(error)
            }
        }
    }

    pub fn load_payload(&self) -> Result<Option<String>, String> {
        if !self.path().exists() {
            return Ok(None);
        }
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let payload: Option<String> =
            WorkspaceDocumentRepository::new(&connection).load_payload()?;

        match payload {
            Some(content) if content.trim().is_empty() => Ok(None),
            Some(content) => {
                serde_json::from_str::<Value>(&content)
                    .map_err(|e| format!("SQLite workspace payload is invalid JSON: {}", e))?;
                Ok(Some(content))
            }
            None => Ok(None),
        }
    }

    pub fn list_revisions(&self) -> Result<Vec<queries::WorkspaceRevisionRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        WorkspaceDocumentRepository::new(&connection).revisions(&self.current_scope())
    }

    pub fn load_revision(&self, revision_id: i64) -> Result<Option<String>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        WorkspaceDocumentRepository::new(&connection)
            .revision_payload(&self.current_scope(), revision_id)
    }

    pub fn start_job(
        &self,
        request: &StartJobRequest,
    ) -> Result<queries::BackgroundJobRow, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let now = unix_timestamp();
        connection
            .execute(
                "INSERT INTO background_jobs (id, scope_id, kind, label, status, total, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'running', ?5, ?6, ?6)",
                params![request.id, self.current_scope(), request.kind, request.label, request.total.max(0), now],
            )
            .map_err(|error| error.to_string())?;
        self.get_job(&connection, &request.id)
    }

    pub fn update_job(
        &self,
        request: &UpdateJobRequest,
    ) -> Result<queries::BackgroundJobRow, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        connection
            .execute(
                "UPDATE background_jobs SET status = ?1, loaded = ?2, total = ?3, detail = ?4, error = ?5, updated_at = ?6 WHERE id = ?7 AND scope_id = ?8",
                params![request.status, request.loaded.max(0), request.total.max(0), request.detail, request.error, unix_timestamp(), request.id, self.current_scope()],
            )
            .map_err(|error| error.to_string())?;
        self.get_job(&connection, &request.id)
    }

    pub fn cancel_job(&self, id: &str) -> Result<bool, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let changed = connection
            .execute(
                "UPDATE background_jobs SET cancel_requested = 1, status = 'cancelling', updated_at = ?1 WHERE id = ?2 AND scope_id = ?3 AND status IN ('running', 'retrying')",
                params![unix_timestamp(), id, self.current_scope()],
            )
            .map_err(|error| error.to_string())?;
        Ok(changed > 0)
    }

    pub fn list_jobs(&self) -> Result<Vec<queries::BackgroundJobRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        connection
            .execute(
                "UPDATE background_jobs SET status = 'interrupted', detail = 'App restarted before job completion', updated_at = ?1 WHERE scope_id = ?2 AND status IN ('running', 'cancelling', 'retrying')",
                params![unix_timestamp(), self.current_scope()],
            )
            .map_err(|error| error.to_string())?;
        let mut statement = connection
            .prepare("SELECT id, scope_id, kind, label, status, loaded, total, detail, error, cancel_requested, created_at, updated_at FROM background_jobs WHERE scope_id = ?1 ORDER BY updated_at DESC LIMIT 50")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([self.current_scope()], background_job_from_row)
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    fn get_job(
        &self,
        connection: &Connection,
        id: &str,
    ) -> Result<queries::BackgroundJobRow, String> {
        connection
            .query_row(
                "SELECT id, scope_id, kind, label, status, loaded, total, detail, error, cancel_requested, created_at, updated_at FROM background_jobs WHERE id = ?1 AND scope_id = ?2",
                params![id, self.current_scope()],
                background_job_from_row,
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Background job '{}' was not found", id))
    }

    pub fn record_import(
        &self,
        source_kind: &str,
        source_name: &str,
        chapter_count: i64,
        paragraph_count: i64,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        ImportRepository::new(&connection).record(
            source_kind,
            source_name,
            chapter_count,
            paragraph_count,
            unix_timestamp(),
        )
    }

    pub fn record_alignment(
        &self,
        chapter_id: &str,
        strategy: &str,
        pair_count: i64,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        AlignmentRepository::new(&connection).record(
            chapter_id,
            strategy,
            pair_count,
            unix_timestamp(),
        )
    }

    pub fn list_books(&self) -> Result<Vec<queries::BookRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        BookRepository::new(&connection).list()
    }

    pub fn create_book(&self, request: &CreateBookRequest) -> Result<queries::BookRow, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        let raw_json = book_raw_json(
            &request.id,
            &request.title,
            &request.author,
            &request.status,
            &request.updated,
            &request.raw_json,
        )?;
        BookRepository::new(&transaction).insert(
            &request.id,
            &request.title,
            &request.author,
            &request.status,
            &request.updated,
            &raw_json,
        )?;
        mutate_workspace_payload(&transaction, |workspace| {
            let books = workspace
                .get_mut("books")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| "Workspace books array is missing".to_string())?;
            books.push(json!({
                "id": request.id,
                "title": request.title,
                "author": request.author,
                "status": request.status,
                "updated": request.updated,
                "chapters": 0,
                "paragraphs": 0
            }));
            workspace
                .get_mut("chaptersByBook")
                .and_then(Value::as_object_mut)
                .ok_or_else(|| "Workspace chaptersByBook object is missing".to_string())?
                .insert(request.id.clone(), Value::Array(Vec::new()));
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "book",
            &request.id,
            "create",
            "{}",
            unix_timestamp(),
        )?;
        let book = BookRepository::new(&transaction)
            .get(&request.id)?
            .ok_or_else(|| format!("Book '{}' could not be created", request.id))?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(book)
    }

    pub fn update_book(&self, request: &UpdateBookRequest) -> Result<queries::BookRow, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        let raw_json = book_raw_json(
            &request.id,
            &request.title,
            &request.author,
            &request.status,
            &request.updated,
            &request.raw_json,
        )?;
        BookRepository::new(&transaction).update(
            &request.id,
            &request.title,
            &request.author,
            &request.status,
            &request.updated,
            &raw_json,
        )?;
        mutate_workspace_payload(&transaction, |workspace| {
            let book = workspace
                .get_mut("books")
                .and_then(Value::as_array_mut)
                .and_then(|books| {
                    books
                        .iter_mut()
                        .find(|book| same_id(book.get("id"), &request.id))
                })
                .ok_or_else(|| {
                    format!("Book '{}' is missing from workspace payload", request.id)
                })?;
            if let Some(book) = book.as_object_mut() {
                if let Ok(Value::Object(raw_book)) =
                    serde_json::from_str::<Value>(&request.raw_json)
                {
                    book.extend(raw_book);
                }
                book.insert("title".to_string(), Value::String(request.title.clone()));
                book.insert("author".to_string(), Value::String(request.author.clone()));
                book.insert("status".to_string(), Value::String(request.status.clone()));
                book.insert(
                    "updated".to_string(),
                    Value::String(request.updated.clone()),
                );
            }
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "book",
            &request.id,
            "update",
            "{}",
            unix_timestamp(),
        )?;
        let book = BookRepository::new(&transaction)
            .get(&request.id)?
            .ok_or_else(|| format!("Book '{}' could not be loaded after update", request.id))?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(book)
    }

    pub fn delete_book(&self, book_id: &str) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        BookRepository::new(&transaction).delete(book_id, unix_timestamp())?;
        mutate_workspace_payload(&transaction, |workspace| {
            if let Some(books) = workspace.get_mut("books").and_then(Value::as_array_mut) {
                books.retain(|book| !same_id(book.get("id"), book_id));
            }
            if let Some(chapters) = workspace
                .get_mut("chaptersByBook")
                .and_then(Value::as_object_mut)
            {
                chapters.remove(book_id);
                let alternate = chapters.keys().find(|key| key.as_str() == book_id).cloned();
                if let Some(key) = alternate {
                    chapters.remove(&key);
                }
            }
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "book",
            book_id,
            "soft-delete",
            "{}",
            unix_timestamp(),
        )?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn create_chapter(
        &self,
        request: &CreateChapterRequest,
    ) -> Result<queries::ChapterRow, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        ChapterRepository::new(&transaction).create(&request.book_id, &request.chapter)?;
        mutate_workspace_payload(&transaction, |workspace| {
            let chapters = workspace
                .get_mut("chaptersByBook")
                .and_then(Value::as_object_mut)
                .ok_or_else(|| "Workspace chaptersByBook object is missing".to_string())?;
            let list = chapters
                .entry(request.book_id.clone())
                .or_insert_with(|| Value::Array(Vec::new()))
                .as_array_mut()
                .ok_or_else(|| "Workspace chapter list is invalid".to_string())?;
            list.push(chapter_value(&request.chapter));
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "chapter",
            &request.chapter.id,
            "create",
            "{}",
            unix_timestamp(),
        )?;
        let chapter = ChapterRepository::new(&transaction)
            .get(&request.book_id, &request.chapter.id)?
            .ok_or_else(|| format!("Chapter '{}' could not be created", request.chapter.id))?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(chapter)
    }

    pub fn delete_chapter(&self, book_id: &str, chapter_id: &str) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        ChapterRepository::new(&transaction).delete(book_id, chapter_id, unix_timestamp())?;
        mutate_workspace_payload(&transaction, |workspace| {
            if let Some(chapters) = workspace
                .get_mut("chaptersByBook")
                .and_then(Value::as_object_mut)
                && let Some(list) = chapters.get_mut(book_id).and_then(Value::as_array_mut)
            {
                list.retain(|chapter| !same_id(chapter.get("id"), chapter_id));
            }
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "chapter",
            chapter_id,
            "soft-delete",
            "{}",
            unix_timestamp(),
        )?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn update_chapter(&self, request: &UpdateChapterRequest) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        ChapterRepository::new(&transaction).update(&request.book_id, &request.chapter)?;
        mutate_workspace_payload(&transaction, |workspace| {
            let list = workspace
                .get_mut("chaptersByBook")
                .and_then(Value::as_object_mut)
                .and_then(|chapters| chapters.get_mut(&request.book_id))
                .and_then(Value::as_array_mut)
                .ok_or_else(|| "Workspace chapter list is missing".to_string())?;
            let existing = list
                .iter_mut()
                .find(|chapter| same_id(chapter.get("id"), &request.chapter.id))
                .ok_or_else(|| {
                    format!(
                        "Chapter '{}' is missing from workspace payload",
                        request.chapter.id
                    )
                })?;
            *existing = chapter_value(&request.chapter);
            Ok(())
        })?;
        AuditRepository::new(&transaction).record(
            "chapter",
            &request.chapter.id,
            "update",
            "{}",
            unix_timestamp(),
        )?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn list_chapters(&self, book_id: &str) -> Result<Vec<queries::ChapterRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        ChapterRepository::new(&connection).list(book_id)
    }

    pub fn list_paragraphs(&self, chapter_id: &str) -> Result<Vec<queries::ParagraphRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        ParagraphRepository::new(&connection).list(chapter_id)
    }

    pub fn update_paragraph(
        &self,
        request: &paragraphs::ParagraphUpdateRequest,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        let existing_raw: String = transaction
            .query_row(
                "SELECT raw_json FROM paragraphs WHERE chapter_id = ?1 AND deleted_at IS NULL AND (id = ?2 OR paragraph_order = ?3) ORDER BY CASE WHEN id = ?2 THEN 0 ELSE 1 END LIMIT 1",
                params![request.chapter_id, request.paragraph_id, request.paragraph_order],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| {
                format!(
                    "Paragraph '{}' was not found in chapter '{}'",
                    request.paragraph_id, request.chapter_id
                )
            })?;
        let mut paragraph: Value = serde_json::from_str(&existing_raw)
            .map_err(|error| format!("Stored paragraph JSON is invalid: {}", error))?;
        if let Some(object) = paragraph.as_object_mut() {
            object.insert("my".to_string(), Value::String(request.burmese.clone()));
            object.insert("note".to_string(), Value::String(request.note.clone()));
            object.insert(
                "footnote".to_string(),
                Value::String(request.footnote.clone()),
            );
            object.insert(
                "reviewStatus".to_string(),
                Value::String(request.review_status.clone()),
            );
        }
        let raw_json = serde_json::to_string(&paragraph)
            .map_err(|error| format!("Updated paragraph could not be serialized: {}", error))?;
        let update = paragraphs::ParagraphUpdate {
            chapter_id: &request.chapter_id,
            paragraph_id: &request.paragraph_id,
            paragraph_order: request.paragraph_order,
            burmese: &request.burmese,
            note: &request.note,
            footnote: &request.footnote,
            review_status: &request.review_status,
            raw_json: &raw_json,
        };
        if !ParagraphRepository::new(&transaction).update(&update)? {
            return Err(format!(
                "Paragraph '{}' was not found in chapter '{}'",
                request.paragraph_id, request.chapter_id
            ));
        }
        AuditRepository::new(&transaction).record(
            "paragraph",
            &request.paragraph_id,
            "update",
            &serde_json::json!({"chapterId": request.chapter_id}).to_string(),
            unix_timestamp(),
        )?;

        let payload: Option<String> = transaction
            .query_row(
                "SELECT payload_json FROM workspace_documents WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if let Some(payload) = payload {
            let mut workspace: Value = serde_json::from_str(&payload)
                .map_err(|error| format!("Stored workspace JSON is invalid: {}", error))?;
            if update_workspace_paragraph(&mut workspace, request) {
                let serialized = serde_json::to_string(&workspace).map_err(|error| {
                    format!("Updated workspace could not be serialized: {}", error)
                })?;
                transaction
                    .execute(
                        "UPDATE workspace_documents SET payload_json = ?1, synced_at = ?2 WHERE id = 1",
                        params![serialized, unix_timestamp()],
                    )
                    .map_err(|error| error.to_string())?;
            }
        }
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn save_chapter_transaction(
        &self,
        request: &transactions::SaveChapterRequest,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        ChapterRepository::new(&transaction).ensure_book_exists(&request.book_id)?;
        replace_chapter_rows(&transaction, &request.book_id, &request.chapter)?;
        replace_workspace_payload(&transaction, &request.workspace_payload)?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn import_chapters_transaction(
        &self,
        request: &transactions::ImportChaptersRequest,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        ChapterRepository::new(&transaction).ensure_book_exists(&request.book_id)?;
        let mut paragraph_count = 0_i64;
        for chapter in &request.chapters {
            paragraph_count += chapter.paragraphs.len() as i64;
            replace_chapter_rows(&transaction, &request.book_id, chapter)?;
        }
        ImportRepository::new(&transaction).record(
            &request.source_kind,
            &request.source_name,
            request.chapters.len() as i64,
            paragraph_count,
            unix_timestamp(),
        )?;
        AuditRepository::new(&transaction).record(
            "import",
            &request.source_name,
            "commit",
            &serde_json::json!({"sourceKind": &request.source_kind, "chapters": request.chapters.len()}).to_string(),
            unix_timestamp(),
        )?;
        replace_workspace_payload(&transaction, &request.workspace_payload)?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn apply_alignment_transaction(
        &self,
        request: &transactions::ApplyAlignmentRequest,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        let mut workspace: Option<Value> = transaction
            .query_row(
                "SELECT payload_json FROM workspace_documents WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| error.to_string())?
            .map(|payload| {
                serde_json::from_str(&payload)
                    .map_err(|error| format!("Stored workspace JSON is invalid: {}", error))
            })
            .transpose()?;

        for pair in &request.pairs {
            let existing_raw: String = transaction
                .query_row(
                    "SELECT raw_json FROM paragraphs WHERE chapter_id = ?1 AND deleted_at IS NULL AND (id = ?2 OR paragraph_order = ?3) ORDER BY CASE WHEN id = ?2 THEN 0 ELSE 1 END LIMIT 1",
                    params![request.chapter_id, pair.paragraph_id, pair.paragraph_order],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| error.to_string())?
                .ok_or_else(|| {
                    format!(
                        "Paragraph '{}' was not found in chapter '{}'",
                        pair.paragraph_id, request.chapter_id
                    )
                })?;
            let mut paragraph: Value = serde_json::from_str(&existing_raw)
                .map_err(|error| format!("Stored paragraph JSON is invalid: {}", error))?;
            let note = paragraph
                .get("note")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let footnote = paragraph
                .get("footnote")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let review_status = paragraph
                .get("reviewStatus")
                .and_then(Value::as_str)
                .unwrap_or("Draft")
                .to_string();
            if let Some(object) = paragraph.as_object_mut() {
                object.insert("my".to_string(), Value::String(pair.burmese.clone()));
            }
            let raw_json = serde_json::to_string(&paragraph)
                .map_err(|error| format!("Aligned paragraph could not be serialized: {}", error))?;
            let update = paragraphs::ParagraphUpdate {
                chapter_id: &request.chapter_id,
                paragraph_id: &pair.paragraph_id,
                paragraph_order: pair.paragraph_order,
                burmese: &pair.burmese,
                note: &note,
                footnote: &footnote,
                review_status: &review_status,
                raw_json: &raw_json,
            };
            if !ParagraphRepository::new(&transaction).update(&update)? {
                return Err(format!(
                    "Paragraph '{}' was not found in chapter '{}'",
                    pair.paragraph_id, request.chapter_id
                ));
            }
            if let Some(workspace) = workspace.as_mut()
                && !update_workspace_burmese(workspace, &request.chapter_id, pair)
            {
                return Err(format!(
                    "Alignment pair '{}' was not found in workspace chapter '{}'",
                    pair.paragraph_id, request.chapter_id
                ));
            }
        }
        if let Some(workspace) = workspace {
            let serialized = serde_json::to_string(&workspace)
                .map_err(|error| format!("Aligned workspace could not be serialized: {}", error))?;
            transaction
                .execute(
                    "UPDATE workspace_documents SET payload_json = ?1, synced_at = ?2 WHERE id = 1",
                    params![serialized, unix_timestamp()],
                )
                .map_err(|error| error.to_string())?;
        }
        AlignmentRepository::new(&transaction).record(
            &request.chapter_id,
            &request.strategy,
            request.pairs.len() as i64,
            unix_timestamp(),
        )?;
        AuditRepository::new(&transaction).record(
            "alignment",
            &request.chapter_id,
            "apply",
            &serde_json::json!({"strategy": &request.strategy, "pairs": request.pairs.len()})
                .to_string(),
            unix_timestamp(),
        )?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn status(&self) -> SqliteStatus {
        let path = self.path();
        SqliteStatus {
            path: path.to_string_lossy().to_string(),
            exists: path.exists(),
            scope_id: self.current_scope(),
        }
    }

    pub fn integrity_check(&self) -> Result<String, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        connection
            .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())
    }

    pub fn purge_deleted(&self) -> Result<u64, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        let mut removed = 0_u64;
        for table in ["paragraphs", "chapters", "books"] {
            removed += transaction
                .execute(
                    &format!("DELETE FROM {} WHERE deleted_at IS NOT NULL", table),
                    [],
                )
                .map_err(|error| error.to_string())? as u64;
        }
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(removed)
    }
}

#[derive(Debug, Serialize)]
pub struct SqliteStatus {
    pub path: String,
    pub exists: bool,
    pub scope_id: String,
}

fn replace_chapter_rows(
    connection: &Connection,
    book_id: &str,
    chapter: &transactions::ChapterInput,
) -> Result<(), String> {
    connection
        .execute(
            "DELETE FROM chapters WHERE id = ?1 AND book_id = ?2",
            params![chapter.id, book_id],
        )
        .map_err(|error| error.to_string())?;
    ChapterRepository::new(connection).insert(
        &chapter.id,
        book_id,
        &chapter.title,
        chapter.chapter_order,
        &json!({
            "id": chapter.id,
            "title": chapter.title,
            "manuscriptOrder": chapter.chapter_order,
            "items": chapter.paragraphs
        })
        .to_string(),
    )?;
    for (paragraph_order, paragraph) in chapter.paragraphs.iter().enumerate() {
        let raw_json = json!({
            "id": paragraph.id,
            "en": paragraph.en,
            "my": paragraph.my,
            "note": paragraph.note,
            "footnote": paragraph.footnote,
            "reviewStatus": paragraph.review_status
        })
        .to_string();
        let record = paragraphs::ParagraphRecord {
            id: &paragraph.id,
            chapter_id: &chapter.id,
            paragraph_order: paragraph_order as i64,
            english: &paragraph.en,
            burmese: &paragraph.my,
            note: &paragraph.note,
            footnote: &paragraph.footnote,
            review_status: &paragraph.review_status,
            raw_json: &raw_json,
        };
        ParagraphRepository::new(connection).insert(&record)?;
    }
    AlignmentRepository::new(connection).record(
        &chapter.id,
        "chapter-transaction",
        chapter.paragraphs.len() as i64,
        unix_timestamp(),
    )
}

fn background_job_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<queries::BackgroundJobRow> {
    Ok(queries::BackgroundJobRow {
        id: row.get(0)?,
        scope_id: row.get(1)?,
        kind: row.get(2)?,
        label: row.get(3)?,
        status: row.get(4)?,
        loaded: row.get(5)?,
        total: row.get(6)?,
        detail: row.get(7)?,
        error: row.get(8)?,
        cancel_requested: row.get::<_, i64>(9)? != 0,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn replace_workspace_payload(connection: &Connection, content: &str) -> Result<(), String> {
    WorkspaceDocumentRepository::new(connection).replace_payload(content, unix_timestamp())
}

fn update_workspace_burmese(
    workspace: &mut Value,
    chapter_id: &str,
    pair: &transactions::AlignmentPair,
) -> bool {
    let Some(chapters_by_book) = workspace
        .get_mut("chaptersByBook")
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    for chapters in chapters_by_book.values_mut() {
        let Some(chapters) = chapters.as_array_mut() else {
            continue;
        };
        for chapter in chapters {
            if chapter.get("id").and_then(Value::as_str) != Some(chapter_id) {
                continue;
            }
            let Some(items) = chapter.get("items").and_then(Value::as_array) else {
                return false;
            };
            let item_index = items
                .iter()
                .position(|item| {
                    item.get("id").and_then(Value::as_str) == Some(pair.paragraph_id.as_str())
                })
                .or_else(|| {
                    usize::try_from(pair.paragraph_order)
                        .ok()
                        .filter(|index| *index < items.len())
                });
            let Some(item_index) = item_index else {
                return false;
            };
            if let Some(item) = chapter
                .get_mut("items")
                .and_then(Value::as_array_mut)
                .and_then(|items| items.get_mut(item_index))
                .and_then(Value::as_object_mut)
            {
                item.insert("my".to_string(), Value::String(pair.burmese.clone()));
            }
            if let Some(burmese_paragraphs) = chapter
                .get_mut("burmeseParagraphs")
                .and_then(Value::as_array_mut)
            {
                while burmese_paragraphs.len() <= item_index {
                    burmese_paragraphs.push(Value::String(String::new()));
                }
                burmese_paragraphs[item_index] = Value::String(pair.burmese.clone());
            }
            return true;
        }
    }
    false
}

fn text_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(value)) => value.to_string(),
        Some(Value::Bool(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn number_value(value: Option<&Value>, fallback: i64) -> i64 {
    value.and_then(Value::as_i64).unwrap_or(fallback)
}

fn stable_id(value: Option<&Value>, prefix: &str, index: usize) -> String {
    let candidate = text_value(value);
    if candidate.is_empty() {
        format!("{}-{}", prefix, index + 1)
    } else {
        candidate
    }
}

fn json_text(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string())
}

pub(crate) fn unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn book_raw_json(
    id: &str,
    title: &str,
    author: &str,
    status: &str,
    updated: &str,
    raw_json: &str,
) -> Result<String, String> {
    if !raw_json.trim().is_empty() {
        serde_json::from_str::<Value>(raw_json)
            .map_err(|error| format!("Book raw_json is invalid JSON: {}", error))?;
        return Ok(raw_json.to_string());
    }
    serde_json::to_string(&json!({
        "id": id,
        "title": title,
        "author": author,
        "status": status,
        "updated": updated
    }))
    .map_err(|error| format!("Book JSON could not be serialized: {}", error))
}

fn same_id(value: Option<&Value>, expected: &str) -> bool {
    match value {
        Some(Value::String(value)) => value == expected,
        Some(Value::Number(value)) => value.to_string() == expected,
        _ => false,
    }
}

fn chapter_value(chapter: &transactions::ChapterInput) -> Value {
    json!({
        "id": chapter.id,
        "title": chapter.title,
        "manuscriptOrder": chapter.chapter_order,
        "items": chapter.paragraphs.iter().map(|paragraph| json!({
            "id": paragraph.id,
            "en": paragraph.en,
            "my": paragraph.my,
            "note": paragraph.note,
            "footnote": paragraph.footnote,
            "reviewStatus": paragraph.review_status
        })).collect::<Vec<_>>()
    })
}

fn mutate_workspace_payload<F>(connection: &Connection, mutator: F) -> Result<(), String>
where
    F: FnOnce(&mut Value) -> Result<(), String>,
{
    let existing: Option<String> = WorkspaceDocumentRepository::new(connection).load_payload()?;
    let mut workspace = existing
        .map(|content| serde_json::from_str::<Value>(&content).map_err(|error| error.to_string()))
        .transpose()?
        .unwrap_or_else(|| {
            json!({
                "version": 1,
                "schemaVersion": 1,
                "books": [],
                "chaptersByBook": {}
            })
        });
    mutator(&mut workspace)?;
    let serialized = serde_json::to_string(&workspace).map_err(|error| error.to_string())?;
    WorkspaceDocumentRepository::new(connection).replace_payload(&serialized, unix_timestamp())
}

fn update_workspace_paragraph(
    workspace: &mut Value,
    request: &paragraphs::ParagraphUpdateRequest,
) -> bool {
    let Some(chapters_by_book) = workspace
        .get_mut("chaptersByBook")
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    for chapters in chapters_by_book.values_mut() {
        let Some(chapters) = chapters.as_array_mut() else {
            continue;
        };
        for chapter in chapters {
            if chapter.get("id").and_then(Value::as_str) != Some(request.chapter_id.as_str()) {
                continue;
            }
            let Some(items) = chapter.get_mut("items").and_then(Value::as_array_mut) else {
                return false;
            };
            let item_index = items
                .iter()
                .position(|item| {
                    item.get("id").and_then(Value::as_str) == Some(request.paragraph_id.as_str())
                })
                .or_else(|| {
                    usize::try_from(request.paragraph_order)
                        .ok()
                        .filter(|index| *index < items.len())
                });
            let Some(item_index) = item_index else {
                return false;
            };
            if let Some(item) = items[item_index].as_object_mut() {
                item.insert("my".to_string(), Value::String(request.burmese.clone()));
                item.insert("note".to_string(), Value::String(request.note.clone()));
                item.insert(
                    "footnote".to_string(),
                    Value::String(request.footnote.clone()),
                );
                item.insert(
                    "reviewStatus".to_string(),
                    Value::String(request.review_status.clone()),
                );
            }
            if let Some(burmese_paragraphs) = chapter
                .get_mut("burmeseParagraphs")
                .and_then(Value::as_array_mut)
            {
                while burmese_paragraphs.len() <= item_index {
                    burmese_paragraphs.push(Value::String(String::new()));
                }
                burmese_paragraphs[item_index] = Value::String(request.burmese.clone());
            }
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{SqliteRepository, paragraphs, transactions};
    use crate::repositories::models::{
        AccountScopeRequest, CreateBookRequest, CreateChapterRequest, UpdateBookRequest,
    };
    use serde_json::{Value, json};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Arc, RwLock};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_path(label: &str) -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be available")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "feather-sqlite-{}-{}-{}",
            label,
            std::process::id(),
            suffix
        ))
    }

    #[test]
    fn workspace_payload_round_trips_as_authoritative_json() {
        let root = test_path("round-trip");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        let payload = json!({
            "schemaVersion": 2,
            "appVersion": "0.2.5",
            "savedAt": "now",
            "books": [{"id": "book-1", "title": "Hudson Taylor"}],
            "chaptersByBook": {"book-1": []}
        })
        .to_string();

        repository
            .sync_workspace(&payload)
            .expect("workspace should sync to SQLite");
        assert_eq!(
            repository
                .load_payload()
                .expect("workspace should load from SQLite"),
            Some(payload)
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn empty_database_has_no_authoritative_payload() {
        let root = test_path("empty");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };

        assert_eq!(
            repository
                .load_payload()
                .expect("empty workspace should load safely"),
            None
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn typed_crud_updates_sqlite_payload_and_soft_deletes() {
        let root = test_path("crud");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        let book = repository
            .create_book(&CreateBookRequest {
                id: "book-crud".to_string(),
                title: "CRUD Book".to_string(),
                author: "Author".to_string(),
                status: "Draft".to_string(),
                updated: "Now".to_string(),
                raw_json: "".to_string(),
            })
            .expect("book should be created");
        assert_eq!(book.title, "CRUD Book");
        repository
            .update_book(&UpdateBookRequest {
                id: "book-crud".to_string(),
                title: "Renamed CRUD Book".to_string(),
                author: "Author".to_string(),
                status: "In progress".to_string(),
                updated: "Later".to_string(),
                raw_json: "".to_string(),
            })
            .expect("book should update");
        repository
            .create_chapter(&CreateChapterRequest {
                book_id: "book-crud".to_string(),
                chapter: transactions::ChapterInput {
                    id: "chapter-crud".to_string(),
                    title: "Chapter 1".to_string(),
                    chapter_order: 1,
                    paragraphs: vec![transactions::ParagraphInput {
                        id: "paragraph-crud".to_string(),
                        en: "English source".to_string(),
                        my: "မြန်မာဘာသာ".to_string(),
                        note: String::new(),
                        footnote: String::new(),
                        review_status: "Draft".to_string(),
                    }],
                },
            })
            .expect("chapter should be created");
        repository
            .delete_chapter("book-crud", "chapter-crud")
            .expect("chapter should soft-delete");
        assert!(
            repository
                .list_chapters("book-crud")
                .expect("chapters should list")
                .is_empty()
        );
        repository
            .delete_book("book-crud")
            .expect("book should soft-delete");
        assert!(
            repository
                .list_books()
                .expect("books should list")
                .is_empty()
        );
        let payload = repository
            .load_payload()
            .expect("payload should load")
            .expect("payload should exist");
        assert!(
            !payload.contains("Renamed CRUD Book"),
            "deleted book should leave active payload clean"
        );
        let connection = repository.connect().expect("database should open");
        let audit_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM audit_log", [], |row| row.get(0))
            .expect("audit entries should exist");
        assert!(audit_count >= 4);
        drop(connection);
        assert_eq!(
            repository
                .integrity_check()
                .expect("database should pass integrity check"),
            "ok"
        );
        assert!(
            repository
                .purge_deleted()
                .expect("deleted records should purge")
                >= 2
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn normalized_records_are_readable_by_scope() {
        let root = test_path("queries");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        let payload = json!({
            "schemaVersion": 2,
            "appVersion": "0.2.5",
            "savedAt": "now",
            "books": [{"id": "book-1", "title": "Hudson Taylor", "author": "Howard Taylor"}],
            "chaptersByBook": {
                "book-1": [{
                    "id": "chapter-1",
                    "title": "Foreword",
                    "items": [{"id": "paragraph-1", "en": "English", "my": "မြန်မာ"}]
                }]
            }
        })
        .to_string();

        repository
            .sync_workspace(&payload)
            .expect("workspace should normalize into SQLite");
        let books = repository.list_books().expect("books should be queryable");
        let chapters = repository
            .list_chapters("book-1")
            .expect("chapters should be queryable");
        let paragraphs = repository
            .list_paragraphs("chapter-1")
            .expect("paragraphs should be queryable");

        assert_eq!(books.len(), 1);
        assert_eq!(chapters.len(), 1);
        assert_eq!(paragraphs.len(), 1);
        assert_eq!(paragraphs[0].burmese, "မြန်မာ");
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn paragraph_update_is_transactional_and_keeps_english_immutable() {
        let root = test_path("paragraph-update");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        let payload = json!({
            "schemaVersion": 2,
            "appVersion": "0.2.5",
            "savedAt": "now",
            "books": [{"id": "book-1", "title": "Hudson Taylor"}],
            "chaptersByBook": {
                "book-1": [{
                    "id": "chapter-1",
                    "title": "Foreword",
                    "englishParagraphs": ["Original English"],
                    "burmeseParagraphs": ["Old Burmese"],
                    "items": [{"id": "paragraph-1", "en": "Original English", "my": "Old Burmese", "note": "", "footnote": "", "reviewStatus": "Draft"}]
                }]
            }
        })
        .to_string();

        repository
            .sync_workspace(&payload)
            .expect("workspace should normalize into SQLite");
        repository
            .update_paragraph(&paragraphs::ParagraphUpdateRequest {
                chapter_id: "chapter-1".to_string(),
                paragraph_id: "paragraph-1".to_string(),
                paragraph_order: 0,
                burmese: "New Burmese".to_string(),
                note: "Translator note".to_string(),
                footnote: String::new(),
                review_status: "Reviewed".to_string(),
            })
            .expect("paragraph update should commit");

        let paragraph = &repository
            .list_paragraphs("chapter-1")
            .expect("paragraph should be queryable")[0];
        assert_eq!(paragraph.english, "Original English");
        assert_eq!(paragraph.burmese, "New Burmese");
        assert_eq!(paragraph.review_status, "Reviewed");

        let stored: Value = serde_json::from_str(
            &repository
                .load_payload()
                .expect("workspace payload should load")
                .expect("workspace payload should exist"),
        )
        .expect("workspace payload should remain valid JSON");
        let item = &stored["chaptersByBook"]["book-1"][0]["items"][0];
        assert_eq!(item["en"], "Original English");
        assert_eq!(item["my"], "New Burmese");
        assert_eq!(
            stored["chaptersByBook"]["book-1"][0]["burmeseParagraphs"][0],
            "New Burmese"
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn chapter_import_and_alignment_commit_as_one_operation() {
        let root = test_path("chapter-transactions");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        let payload = json!({
            "schemaVersion": 2,
            "appVersion": "0.2.5",
            "savedAt": "now",
            "books": [{"id": "book-1", "title": "Hudson Taylor"}],
            "chaptersByBook": {"book-1": []}
        })
        .to_string();
        repository
            .sync_workspace(&payload)
            .expect("workspace should normalize into SQLite");

        let imported_payload = json!({
            "schemaVersion": 2,
            "appVersion": "0.2.5",
            "savedAt": "now",
            "books": [{"id": "book-1", "title": "Hudson Taylor"}],
            "chaptersByBook": {"book-1": [{
                "id": "chapter-1",
                "title": "Foreword",
                "englishParagraphs": ["Immutable English"],
                "burmeseParagraphs": ["Old Burmese"],
                "items": [{"id": "paragraph-1", "en": "Immutable English", "my": "Old Burmese", "note": "", "footnote": "", "reviewStatus": "Draft"}]
            }]}
        })
        .to_string();
        repository
            .import_chapters_transaction(&transactions::ImportChaptersRequest {
                book_id: "book-1".to_string(),
                chapters: vec![transactions::ChapterInput {
                    id: "chapter-1".to_string(),
                    title: "Foreword".to_string(),
                    chapter_order: 0,
                    paragraphs: vec![transactions::ParagraphInput {
                        id: "paragraph-1".to_string(),
                        en: "Immutable English".to_string(),
                        my: "Old Burmese".to_string(),
                        note: String::new(),
                        footnote: String::new(),
                        review_status: "Draft".to_string(),
                    }],
                }],
                source_kind: "dual-manuscript".to_string(),
                source_name: "test.docx".to_string(),
                workspace_payload: imported_payload,
            })
            .expect("chapter import should commit");
        repository
            .apply_alignment_transaction(&transactions::ApplyAlignmentRequest {
                chapter_id: "chapter-1".to_string(),
                strategy: "rule-order".to_string(),
                pairs: vec![transactions::AlignmentPair {
                    paragraph_id: "paragraph-1".to_string(),
                    paragraph_order: 0,
                    burmese: "New Burmese".to_string(),
                }],
            })
            .expect("alignment should commit");

        let paragraph = &repository
            .list_paragraphs("chapter-1")
            .expect("imported paragraph should be queryable")[0];
        assert_eq!(paragraph.english, "Immutable English");
        assert_eq!(paragraph.burmese, "New Burmese");
        fs::remove_dir_all(root).expect("test directory should be removed");
    }

    #[test]
    fn account_scopes_use_separate_sqlite_workspaces() {
        let root = test_path("account-scopes");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            root: root.clone(),
            scope: Arc::new(RwLock::new("local".to_string())),
        };
        repository
            .switch_scope(&AccountScopeRequest {
                account_id: "account-alpha".to_string(),
            })
            .expect("alpha scope should open");
        let payload = json!({
            "schemaVersion": 4,
            "accountId": "account-alpha",
            "books": [{"id": "alpha-book", "title": "Alpha Book"}],
            "chaptersByBook": {"alpha-book": []}
        })
        .to_string();
        repository
            .sync_workspace(&payload)
            .expect("alpha workspace should save");
        repository
            .switch_scope(&AccountScopeRequest {
                account_id: "account-beta".to_string(),
            })
            .expect("beta scope should open");
        assert!(
            repository
                .list_books()
                .expect("beta books should list")
                .is_empty()
        );
        repository
            .switch_scope(&AccountScopeRequest {
                account_id: "account-alpha".to_string(),
            })
            .expect("alpha scope should reopen");
        assert_eq!(
            repository
                .list_books()
                .expect("alpha books should list")
                .len(),
            1
        );
        fs::remove_dir_all(root).expect("test directory should be removed");
    }
}
