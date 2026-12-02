use rusqlite::{Connection, params};

pub fn record(
    connection: &Connection,
    source_kind: &str,
    source_name: &str,
    chapter_count: i64,
    paragraph_count: i64,
    created_at: i64,
) -> Result<(), String> {
    if source_kind.trim().is_empty() {
        return Err("Import source kind cannot be empty".to_string());
    }
    if chapter_count < 0 || paragraph_count < 0 {
        return Err("Import counts cannot be negative".to_string());
    }
    connection
        .execute(
            "INSERT INTO import_runs (source_kind, source_name, chapter_count, paragraph_count, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![source_kind, source_name, chapter_count, paragraph_count, created_at],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
