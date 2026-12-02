use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BookRow {
    pub id: String,
    pub title: String,
    pub author: String,
    pub status: String,
    pub updated: String,
}

#[derive(Debug, Serialize)]
pub struct ChapterRow {
    pub id: String,
    pub book_id: String,
    pub title: String,
    pub chapter_order: i64,
}

#[derive(Debug, Serialize)]
pub struct ParagraphRow {
    pub id: String,
    pub chapter_id: String,
    pub paragraph_order: i64,
    pub english: String,
    pub burmese: String,
    pub note: String,
    pub footnote: String,
    pub review_status: String,
}

#[derive(Debug, Serialize)]
pub struct WorkspaceRevisionRow {
    pub id: i64,
    pub scope_id: String,
    pub saved_at: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct BackgroundJobRow {
    pub id: String,
    pub scope_id: String,
    pub kind: String,
    pub label: String,
    pub status: String,
    pub loaded: i64,
    pub total: i64,
    pub detail: String,
    pub error: String,
    pub cancel_requested: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

pub fn books(connection: &Connection) -> Result<Vec<BookRow>, String> {
    let mut statement = connection
        .prepare("SELECT id, title, author, status, updated FROM books WHERE deleted_at IS NULL ORDER BY updated DESC, id")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok(BookRow {
                id: row.get(0)?,
                title: row.get(1)?,
                author: row.get(2)?,
                status: row.get(3)?,
                updated: row.get(4)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

pub fn chapters(connection: &Connection, book_id: &str) -> Result<Vec<ChapterRow>, String> {
    let mut statement = connection
        .prepare("SELECT id, book_id, title, chapter_order FROM chapters WHERE book_id = ?1 AND deleted_at IS NULL ORDER BY chapter_order, id")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([book_id], |row| {
            Ok(ChapterRow {
                id: row.get(0)?,
                book_id: row.get(1)?,
                title: row.get(2)?,
                chapter_order: row.get(3)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

pub fn paragraphs(connection: &Connection, chapter_id: &str) -> Result<Vec<ParagraphRow>, String> {
    let mut statement = connection
        .prepare("SELECT id, chapter_id, paragraph_order, english, burmese, note, footnote, review_status FROM paragraphs WHERE chapter_id = ?1 AND deleted_at IS NULL ORDER BY paragraph_order, id")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([chapter_id], |row| {
            Ok(ParagraphRow {
                id: row.get(0)?,
                chapter_id: row.get(1)?,
                paragraph_order: row.get(2)?,
                english: row.get(3)?,
                burmese: row.get(4)?,
                note: row.get(5)?,
                footnote: row.get(6)?,
                review_status: row.get(7)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}
