use rusqlite::{Connection, params};
use serde::Deserialize;

pub struct ParagraphRecord<'a> {
    pub id: &'a str,
    pub chapter_id: &'a str,
    pub paragraph_order: i64,
    pub english: &'a str,
    pub burmese: &'a str,
    pub note: &'a str,
    pub footnote: &'a str,
    pub review_status: &'a str,
    pub raw_json: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct ParagraphUpdateRequest {
    pub chapter_id: String,
    pub paragraph_id: String,
    pub paragraph_order: i64,
    pub burmese: String,
    pub note: String,
    pub footnote: String,
    pub review_status: String,
}

pub struct ParagraphUpdate<'a> {
    pub chapter_id: &'a str,
    pub paragraph_id: &'a str,
    pub paragraph_order: i64,
    pub burmese: &'a str,
    pub note: &'a str,
    pub footnote: &'a str,
    pub review_status: &'a str,
    pub raw_json: &'a str,
}

pub fn clear(connection: &Connection) -> Result<(), String> {
    connection
        .execute("DELETE FROM paragraphs", [])
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn insert(connection: &Connection, record: &ParagraphRecord<'_>) -> Result<(), String> {
    if record.id.trim().is_empty() {
        return Err("Paragraph id cannot be empty".to_string());
    }
    if record.chapter_id.trim().is_empty() {
        return Err("Paragraph chapter id cannot be empty".to_string());
    }
    if record.paragraph_order < 0 {
        return Err("Paragraph order cannot be negative".to_string());
    }
    connection
        .execute(
            "INSERT INTO paragraphs (id, chapter_id, paragraph_order, english, burmese, note, footnote, review_status, raw_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                record.id,
                record.chapter_id,
                record.paragraph_order,
                record.english,
                record.burmese,
                record.note,
                record.footnote,
                record.review_status,
                record.raw_json
            ],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn update(connection: &Connection, update: &ParagraphUpdate<'_>) -> Result<bool, String> {
    if update.chapter_id.trim().is_empty() || update.paragraph_id.trim().is_empty() {
        return Err("Paragraph update requires chapter and paragraph ids".to_string());
    }
    if update.paragraph_order < 0 {
        return Err("Paragraph order cannot be negative".to_string());
    }
    let changed = connection
        .execute(
            "UPDATE paragraphs SET burmese = ?1, note = ?2, footnote = ?3, review_status = ?4, raw_json = ?5 WHERE chapter_id = ?6 AND id = ?7 AND deleted_at IS NULL",
            params![
                update.burmese,
                update.note,
                update.footnote,
                update.review_status,
                update.raw_json,
                update.chapter_id,
                update.paragraph_id
            ],
        )
        .map_err(|error| error.to_string())?;
    if changed > 0 {
        return Ok(true);
    }

    let changed = connection
        .execute(
            "UPDATE paragraphs SET burmese = ?1, note = ?2, footnote = ?3, review_status = ?4, raw_json = ?5 WHERE chapter_id = ?6 AND paragraph_order = ?7 AND deleted_at IS NULL",
            params![
                update.burmese,
                update.note,
                update.footnote,
                update.review_status,
                update.raw_json,
                update.chapter_id,
                update.paragraph_order
            ],
        )
        .map_err(|error| error.to_string())?;
    Ok(changed > 0)
}
