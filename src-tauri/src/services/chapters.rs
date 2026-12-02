use rusqlite::{Connection, params};

fn require_reference(field: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        Err(format!("{} cannot be empty", field))
    } else {
        Ok(())
    }
}

pub fn clear(connection: &Connection) -> Result<(), String> {
    connection
        .execute("DELETE FROM chapters", [])
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn insert(
    connection: &Connection,
    id: &str,
    book_id: &str,
    title: &str,
    chapter_order: i64,
    raw_json: &str,
) -> Result<(), String> {
    require_reference("Chapter id", id)?;
    require_reference("Chapter book id", book_id)?;
    connection
        .execute(
            "INSERT INTO chapters (id, book_id, title, chapter_order, raw_json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, book_id, title, chapter_order, raw_json],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
