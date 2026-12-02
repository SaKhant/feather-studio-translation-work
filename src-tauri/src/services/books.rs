use rusqlite::{Connection, params};

fn require_id(id: &str) -> Result<(), String> {
    if id.trim().is_empty() {
        Err("Book id cannot be empty".to_string())
    } else {
        Ok(())
    }
}

pub fn clear(connection: &Connection) -> Result<(), String> {
    connection
        .execute("DELETE FROM books", [])
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn insert(
    connection: &Connection,
    id: &str,
    title: &str,
    author: &str,
    status: &str,
    updated: &str,
    raw_json: &str,
) -> Result<(), String> {
    require_id(id)?;
    connection
        .execute(
            "INSERT INTO books (id, title, author, status, updated, raw_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, title, author, status, updated, raw_json],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
