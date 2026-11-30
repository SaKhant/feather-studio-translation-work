use rusqlite::{Connection, params};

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
    connection
        .execute(
            "INSERT INTO chapters (id, book_id, title, chapter_order, raw_json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, book_id, title, chapter_order, raw_json],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
