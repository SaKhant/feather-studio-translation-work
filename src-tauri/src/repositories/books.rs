use crate::services::{books as book_service, queries::BookRow};
use rusqlite::{Connection, OptionalExtension, params};

pub struct BookRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> BookRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn clear(&self) -> Result<(), String> {
        book_service::clear(self.connection)
    }

    pub fn insert(
        &self,
        id: &str,
        title: &str,
        author: &str,
        status: &str,
        updated: &str,
        raw_json: &str,
    ) -> Result<(), String> {
        book_service::insert(
            self.connection,
            id,
            title,
            author,
            status,
            updated,
            raw_json,
        )
    }

    pub fn list(&self) -> Result<Vec<BookRow>, String> {
        crate::services::queries::books(self.connection)
    }

    pub fn get(&self, id: &str) -> Result<Option<BookRow>, String> {
        self.connection
            .query_row(
                "SELECT id, title, author, status, updated FROM books WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| {
                    Ok(BookRow {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        author: row.get(2)?,
                        status: row.get(3)?,
                        updated: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn update(
        &self,
        id: &str,
        title: &str,
        author: &str,
        status: &str,
        updated: &str,
        raw_json: &str,
    ) -> Result<(), String> {
        if id.trim().is_empty() {
            return Err("Book id cannot be empty".to_string());
        }
        let changed = self
            .connection
            .execute(
                "UPDATE books SET title = ?1, author = ?2, status = ?3, updated = ?4, raw_json = ?5 WHERE id = ?6 AND deleted_at IS NULL",
                params![title, author, status, updated, raw_json, id],
            )
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            Err(format!("Book '{}' was not found", id))
        } else {
            Ok(())
        }
    }

    pub fn delete(&self, id: &str, deleted_at: i64) -> Result<(), String> {
        if id.trim().is_empty() {
            return Err("Book id cannot be empty".to_string());
        }
        let changed = self
            .connection
            .execute(
                "UPDATE books SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
                params![deleted_at, id],
            )
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            Err(format!("Book '{}' was not found", id))
        } else {
            Ok(())
        }
    }
}
