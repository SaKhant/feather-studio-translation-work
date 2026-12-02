use crate::services::{
    chapters as chapter_service, queries::ChapterRow, transactions::ChapterInput,
};
use rusqlite::params;
use rusqlite::{Connection, OptionalExtension};

pub struct ChapterRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> ChapterRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn clear(&self) -> Result<(), String> {
        chapter_service::clear(self.connection)
    }

    pub fn insert(
        &self,
        id: &str,
        book_id: &str,
        title: &str,
        chapter_order: i64,
        raw_json: &str,
    ) -> Result<(), String> {
        chapter_service::insert(self.connection, id, book_id, title, chapter_order, raw_json)
    }

    pub fn list(&self, book_id: &str) -> Result<Vec<ChapterRow>, String> {
        crate::services::queries::chapters(self.connection, book_id)
    }

    pub fn get(&self, book_id: &str, chapter_id: &str) -> Result<Option<ChapterRow>, String> {
        self.connection
            .query_row(
                "SELECT id, book_id, title, chapter_order FROM chapters WHERE book_id = ?1 AND id = ?2 AND deleted_at IS NULL",
                params![book_id, chapter_id],
                |row| {
                    Ok(ChapterRow {
                        id: row.get(0)?,
                        book_id: row.get(1)?,
                        title: row.get(2)?,
                        chapter_order: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn ensure_book_exists(&self, book_id: &str) -> Result<(), String> {
        let exists: Option<String> = self
            .connection
            .query_row(
                "SELECT id FROM books WHERE id = ?1 AND deleted_at IS NULL",
                [book_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        if exists.is_some() {
            Ok(())
        } else {
            Err(format!("Book '{}' was not found", book_id))
        }
    }

    pub fn create(&self, book_id: &str, chapter: &ChapterInput) -> Result<(), String> {
        self.ensure_book_exists(book_id)?;
        self.insert(
            &chapter.id,
            book_id,
            &chapter.title,
            chapter.chapter_order,
            &serde_json::json!({
                "id": chapter.id,
                "title": chapter.title,
                "manuscriptOrder": chapter.chapter_order,
                "items": chapter.paragraphs
            })
            .to_string(),
        )?;
        let paragraphs = crate::repositories::paragraphs::ParagraphRepository::new(self.connection);
        for (paragraph_order, paragraph) in chapter.paragraphs.iter().enumerate() {
            let raw_json = serde_json::json!({
                "id": paragraph.id,
                "en": paragraph.en,
                "my": paragraph.my,
                "note": paragraph.note,
                "footnote": paragraph.footnote,
                "reviewStatus": paragraph.review_status
            })
            .to_string();
            let record = crate::services::paragraphs::ParagraphRecord {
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
            paragraphs.insert(&record)?;
        }
        crate::repositories::alignment::AlignmentRepository::new(self.connection).record(
            &chapter.id,
            "chapter-create",
            chapter.paragraphs.len() as i64,
            crate::sqlite::unix_timestamp(),
        )
    }

    pub fn delete(&self, book_id: &str, chapter_id: &str, deleted_at: i64) -> Result<(), String> {
        self.ensure_book_exists(book_id)?;
        if chapter_id.trim().is_empty() {
            return Err("Chapter id cannot be empty".to_string());
        }
        let changed = self
            .connection
            .execute(
                "UPDATE chapters SET deleted_at = ?1 WHERE id = ?2 AND book_id = ?3 AND deleted_at IS NULL",
                params![deleted_at, chapter_id, book_id],
            )
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            Err(format!("Chapter '{}' was not found", chapter_id))
        } else {
            Ok(())
        }
    }

    pub fn update(&self, book_id: &str, chapter: &ChapterInput) -> Result<(), String> {
        self.ensure_book_exists(book_id)?;
        if chapter.id.trim().is_empty() {
            return Err("Chapter id cannot be empty".to_string());
        }
        let changed = self
            .connection
            .execute(
                "UPDATE chapters SET title = ?1, chapter_order = ?2, raw_json = ?3 WHERE id = ?4 AND book_id = ?5 AND deleted_at IS NULL",
                params![
                    chapter.title,
                    chapter.chapter_order,
                    serde_json::json!({
                        "id": chapter.id,
                        "title": chapter.title,
                        "manuscriptOrder": chapter.chapter_order,
                        "items": chapter.paragraphs
                    })
                    .to_string(),
                    chapter.id,
                    book_id
                ],
            )
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            return Err(format!("Chapter '{}' was not found", chapter.id));
        }
        self.connection
            .execute(
                "DELETE FROM paragraphs WHERE chapter_id = ?1",
                [chapter.id.as_str()],
            )
            .map_err(|error| error.to_string())?;
        let paragraphs = crate::repositories::paragraphs::ParagraphRepository::new(self.connection);
        for (paragraph_order, paragraph) in chapter.paragraphs.iter().enumerate() {
            let raw_json = serde_json::json!({
                "id": paragraph.id,
                "en": paragraph.en,
                "my": paragraph.my,
                "note": paragraph.note,
                "footnote": paragraph.footnote,
                "reviewStatus": paragraph.review_status
            })
            .to_string();
            paragraphs.insert(&crate::services::paragraphs::ParagraphRecord {
                id: &paragraph.id,
                chapter_id: &chapter.id,
                paragraph_order: paragraph_order as i64,
                english: &paragraph.en,
                burmese: &paragraph.my,
                note: &paragraph.note,
                footnote: &paragraph.footnote,
                review_status: &paragraph.review_status,
                raw_json: &raw_json,
            })?;
        }
        crate::repositories::alignment::AlignmentRepository::new(self.connection).record(
            &chapter.id,
            "chapter-update",
            chapter.paragraphs.len() as i64,
            crate::sqlite::unix_timestamp(),
        )
    }
}
