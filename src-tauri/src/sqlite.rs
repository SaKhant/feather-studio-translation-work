use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

use crate::services::{
    alignment, books, chapters, imports, migrations, paragraphs, queries, transactions,
};

pub struct SqliteRepository {
    path: PathBuf,
}

impl SqliteRepository {
    pub fn for_app(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self {
            path: dir.join("feather-workspace.db"),
        })
    }

    fn connect(&self) -> Result<Connection, String> {
        Connection::open(&self.path).map_err(|e| e.to_string())
    }

    fn initialize(connection: &Connection) -> Result<(), String> {
        migrations::run(connection)
    }

    pub fn sync_workspace(&self, content: &str) -> Result<(), String> {
        let document: Value = serde_json::from_str(content)
            .map_err(|e| format!("Cannot index invalid workspace JSON: {}", e))?;
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|e| e.to_string())?;
        let schema_version = document
            .get("schemaVersion")
            .or_else(|| document.get("version"))
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let app_version = text_value(document.get("appVersion"));
        let saved_at = text_value(document.get("savedAt"));
        let synced_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);

        transaction
            .execute(
                "INSERT INTO workspace_documents (id, schema_version, app_version, saved_at, payload_json, synced_at) VALUES (1, ?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO UPDATE SET schema_version=excluded.schema_version, app_version=excluded.app_version, saved_at=excluded.saved_at, payload_json=excluded.payload_json, synced_at=excluded.synced_at",
                params![schema_version, app_version, saved_at, content, synced_at],
            )
            .map_err(|e| e.to_string())?;
        paragraphs::clear(&transaction)?;
        chapters::clear(&transaction)?;
        books::clear(&transaction)?;

        let chapters_by_book = document.get("chaptersByBook").and_then(Value::as_object);
        if let Some(books) = document.get("books").and_then(Value::as_array) {
            for (book_index, book) in books.iter().enumerate() {
                let book_id = stable_id(book.get("id"), "book", book_index);
                books::insert(
                    &transaction,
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
                    chapters::insert(
                        &transaction,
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
                            paragraphs::insert(&transaction, &paragraph_record)?;
                        }
                    }
                    alignment::record(
                        &transaction,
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

    pub fn load_payload(&self) -> Result<Option<String>, String> {
        if !self.path.exists() {
            return Ok(None);
        }
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        let payload: Option<String> = connection
            .query_row(
                "SELECT payload_json FROM workspace_documents WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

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

    pub fn record_import(
        &self,
        source_kind: &str,
        source_name: &str,
        chapter_count: i64,
        paragraph_count: i64,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        imports::record(
            &connection,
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
        alignment::record(
            &connection,
            chapter_id,
            strategy,
            pair_count,
            unix_timestamp(),
        )
    }

    pub fn list_books(&self) -> Result<Vec<queries::BookRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        queries::books(&connection)
    }

    pub fn list_chapters(&self, book_id: &str) -> Result<Vec<queries::ChapterRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        queries::chapters(&connection, book_id)
    }

    pub fn list_paragraphs(&self, chapter_id: &str) -> Result<Vec<queries::ParagraphRow>, String> {
        let connection = self.connect()?;
        Self::initialize(&connection)?;
        queries::paragraphs(&connection, chapter_id)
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
                "SELECT raw_json FROM paragraphs WHERE chapter_id = ?1 AND (id = ?2 OR paragraph_order = ?3) ORDER BY CASE WHEN id = ?2 THEN 0 ELSE 1 END LIMIT 1",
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
        if !paragraphs::update(&transaction, &update)? {
            return Err(format!(
                "Paragraph '{}' was not found in chapter '{}'",
                request.paragraph_id, request.chapter_id
            ));
        }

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
        ensure_book_exists(&transaction, &request.book_id)?;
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
        ensure_book_exists(&transaction, &request.book_id)?;
        let mut paragraph_count = 0_i64;
        for chapter in &request.chapters {
            paragraph_count += chapter.paragraphs.len() as i64;
            replace_chapter_rows(&transaction, &request.book_id, chapter)?;
        }
        imports::record(
            &transaction,
            &request.source_kind,
            &request.source_name,
            request.chapters.len() as i64,
            paragraph_count,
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
                    "SELECT raw_json FROM paragraphs WHERE chapter_id = ?1 AND (id = ?2 OR paragraph_order = ?3) ORDER BY CASE WHEN id = ?2 THEN 0 ELSE 1 END LIMIT 1",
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
            if !paragraphs::update(&transaction, &update)? {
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
        alignment::record(
            &transaction,
            &request.chapter_id,
            &request.strategy,
            request.pairs.len() as i64,
            unix_timestamp(),
        )?;
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn status(&self) -> SqliteStatus {
        SqliteStatus {
            path: self.path.to_string_lossy().to_string(),
            exists: self.path.exists(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SqliteStatus {
    pub path: String,
    pub exists: bool,
}

fn ensure_book_exists(connection: &Connection, book_id: &str) -> Result<(), String> {
    let exists: Option<String> = connection
        .query_row("SELECT id FROM books WHERE id = ?1", [book_id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|error| error.to_string())?;
    if exists.is_some() {
        Ok(())
    } else {
        Err(format!("Book '{}' was not found", book_id))
    }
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
    chapters::insert(
        connection,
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
        paragraphs::insert(connection, &record)?;
    }
    alignment::record(
        connection,
        &chapter.id,
        "chapter-transaction",
        chapter.paragraphs.len() as i64,
        unix_timestamp(),
    )
}

fn replace_workspace_payload(connection: &Connection, content: &str) -> Result<(), String> {
    let document: Value = serde_json::from_str(content)
        .map_err(|error| format!("Cannot save invalid workspace JSON: {}", error))?;
    let schema_version = document
        .get("schemaVersion")
        .or_else(|| document.get("version"))
        .and_then(Value::as_i64)
        .unwrap_or(1);
    let app_version = text_value(document.get("appVersion"));
    let saved_at = text_value(document.get("savedAt"));
    let updated = connection
        .execute(
            "UPDATE workspace_documents SET schema_version = ?1, app_version = ?2, saved_at = ?3, payload_json = ?4, synced_at = ?5 WHERE id = 1",
            params![schema_version, app_version, saved_at, content, unix_timestamp()],
        )
        .map_err(|error| error.to_string())?;
    if updated == 0 {
        connection
            .execute(
                "INSERT INTO workspace_documents (id, schema_version, app_version, saved_at, payload_json, synced_at) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                params![schema_version, app_version, saved_at, content, unix_timestamp()],
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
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

fn unix_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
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
    use serde_json::{Value, json};
    use std::fs;
    use std::path::PathBuf;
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
            path: root.join("feather-workspace.db"),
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
            path: root.join("feather-workspace.db"),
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
    fn normalized_records_are_readable_by_scope() {
        let root = test_path("queries");
        fs::create_dir_all(&root).expect("test directory should be created");
        let repository = SqliteRepository {
            path: root.join("feather-workspace.db"),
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
            path: root.join("feather-workspace.db"),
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
            path: root.join("feather-workspace.db"),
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
}
