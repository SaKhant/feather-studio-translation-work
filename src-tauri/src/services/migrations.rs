use rusqlite::Connection;

pub const DATABASE_SCHEMA_VERSION: i64 = 1;

/// Apply all SQLite schema migrations in one idempotent transaction.
pub fn run(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;

            CREATE TABLE IF NOT EXISTS workspace_documents (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                schema_version INTEGER NOT NULL,
                app_version TEXT NOT NULL DEFAULT '',
                saved_at TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL,
                synced_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS books (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                author TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT '',
                updated TEXT NOT NULL DEFAULT '',
                raw_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS chapters (
                id TEXT PRIMARY KEY,
                book_id TEXT NOT NULL,
                title TEXT NOT NULL DEFAULT '',
                chapter_order INTEGER NOT NULL DEFAULT 0,
                raw_json TEXT NOT NULL,
                FOREIGN KEY (book_id) REFERENCES books(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS paragraphs (
                id TEXT PRIMARY KEY,
                chapter_id TEXT NOT NULL,
                paragraph_order INTEGER NOT NULL,
                english TEXT NOT NULL DEFAULT '',
                burmese TEXT NOT NULL DEFAULT '',
                note TEXT NOT NULL DEFAULT '',
                footnote TEXT NOT NULL DEFAULT '',
                review_status TEXT NOT NULL DEFAULT 'Draft',
                raw_json TEXT NOT NULL,
                FOREIGN KEY (chapter_id) REFERENCES chapters(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS import_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_kind TEXT NOT NULL,
                source_name TEXT NOT NULL DEFAULT '',
                chapter_count INTEGER NOT NULL DEFAULT 0,
                paragraph_count INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS alignment_runs (
                chapter_id TEXT PRIMARY KEY,
                strategy TEXT NOT NULL,
                pair_count INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL,
                FOREIGN KEY (chapter_id) REFERENCES chapters(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_chapters_book_order ON chapters(book_id, chapter_order);
            CREATE INDEX IF NOT EXISTS idx_paragraphs_chapter_order ON paragraphs(chapter_id, paragraph_order);
            CREATE INDEX IF NOT EXISTS idx_import_runs_created_at ON import_runs(created_at);
            "#,
        )
        .map_err(|error| error.to_string())?;

    let current: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if current < DATABASE_SCHEMA_VERSION {
        connection
            .execute_batch(&format!(
                "PRAGMA user_version = {};",
                DATABASE_SCHEMA_VERSION
            ))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
