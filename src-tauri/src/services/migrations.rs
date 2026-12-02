use rusqlite::Connection;

pub const DATABASE_SCHEMA_VERSION: i64 = 6;

const MIGRATION_V1: &str = r#"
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
"#;

const MIGRATION_V2: &str = r#"
CREATE INDEX IF NOT EXISTS idx_chapters_book_id ON chapters(book_id);
CREATE INDEX IF NOT EXISTS idx_paragraphs_chapter_id ON paragraphs(chapter_id);
CREATE INDEX IF NOT EXISTS idx_alignment_runs_updated_at ON alignment_runs(updated_at);
CREATE INDEX IF NOT EXISTS idx_workspace_documents_saved_at ON workspace_documents(saved_at);
"#;

const MIGRATION_V3: &str = r#"
ALTER TABLE books ADD COLUMN deleted_at INTEGER;
ALTER TABLE chapters ADD COLUMN deleted_at INTEGER;
ALTER TABLE paragraphs ADD COLUMN deleted_at INTEGER;
CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    action TEXT NOT NULL,
    details_json TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_books_active ON books(deleted_at, updated);
CREATE INDEX IF NOT EXISTS idx_chapters_active ON chapters(book_id, deleted_at, chapter_order);
CREATE INDEX IF NOT EXISTS idx_paragraphs_active ON paragraphs(chapter_id, deleted_at, paragraph_order);
CREATE INDEX IF NOT EXISTS idx_audit_log_entity ON audit_log(entity_type, entity_id, created_at);
"#;

const MIGRATION_V4: &str = r#"
CREATE TABLE IF NOT EXISTS workspace_scopes (
    scope_id TEXT PRIMARY KEY,
    created_at INTEGER NOT NULL,
    last_opened_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workspace_scopes_last_opened ON workspace_scopes(last_opened_at);
"#;

const MIGRATION_V5: &str = r#"
CREATE TABLE IF NOT EXISTS workspace_revisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    scope_id TEXT NOT NULL,
    saved_at TEXT NOT NULL DEFAULT '',
    payload_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workspace_revisions_scope_created ON workspace_revisions(scope_id, created_at DESC);
"#;

const MIGRATION_V6: &str = r#"
CREATE TABLE IF NOT EXISTS background_jobs (
    id TEXT PRIMARY KEY,
    scope_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    label TEXT NOT NULL,
    status TEXT NOT NULL,
    loaded INTEGER NOT NULL DEFAULT 0,
    total INTEGER NOT NULL DEFAULT 0,
    detail TEXT NOT NULL DEFAULT '',
    error TEXT NOT NULL DEFAULT '',
    cancel_requested INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_background_jobs_scope_updated ON background_jobs(scope_id, updated_at DESC);
"#;

const MIGRATIONS: &[(i64, &str)] = &[
    (1, MIGRATION_V1),
    (2, MIGRATION_V2),
    (3, MIGRATION_V3),
    (4, MIGRATION_V4),
    (5, MIGRATION_V5),
    (6, MIGRATION_V6),
];

/// Apply schema migrations without replacing or rewriting user content.
///
/// The initial schema is deliberately idempotent so databases created by the
/// earlier v0.2.x builds can move from user_version 0 or 1 to the current
/// version safely. Each later migration runs in its own transaction.
pub fn run(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(|error| error.to_string())?;

    let current: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if current > DATABASE_SCHEMA_VERSION {
        return Err(format!(
            "SQLite database schema version {} is newer than this app supports ({})",
            current, DATABASE_SCHEMA_VERSION
        ));
    }

    let mut applied = current;
    for &(version, sql) in MIGRATIONS.iter().filter(|(version, _)| *version > current) {
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        transaction
            .execute_batch(sql)
            .map_err(|error| format!("SQLite migration {} failed: {}", version, error))?;
        transaction
            .execute_batch(&format!("PRAGMA user_version = {};", version))
            .map_err(|error| {
                format!(
                    "SQLite migration {} could not be recorded: {}",
                    version, error
                )
            })?;
        transaction.commit().map_err(|error| error.to_string())?;
        applied = version;
    }

    if applied != DATABASE_SCHEMA_VERSION {
        return Err(format!(
            "SQLite schema migration stopped at version {}, expected {}",
            applied, DATABASE_SCHEMA_VERSION
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DATABASE_SCHEMA_VERSION, MIGRATION_V1, run};
    use rusqlite::Connection;

    #[test]
    fn creates_schema_with_foreign_keys_and_indexes() {
        let connection = Connection::open_in_memory().expect("in-memory database should open");
        run(&connection).expect("schema should migrate");

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("schema version should be readable");
        let foreign_keys: i64 = connection
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("foreign key pragma should be readable");
        assert_eq!(version, DATABASE_SCHEMA_VERSION);
        assert_eq!(foreign_keys, 1);

        let index_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name IN ('idx_chapters_book_id', 'idx_paragraphs_chapter_id', 'idx_alignment_runs_updated_at', 'idx_workspace_documents_saved_at', 'idx_audit_log_entity')",
                [],
                |row| row.get(0),
            )
            .expect("schema indexes should be queryable");
        assert_eq!(index_count, 5);

        connection
            .execute(
                "INSERT INTO books (id, raw_json) VALUES ('book-1', '{}')",
                [],
            )
            .expect("book should insert");
        connection
            .execute(
                "INSERT INTO chapters (id, book_id, raw_json) VALUES ('chapter-1', 'book-1', '{}')",
                [],
            )
            .expect("chapter should insert");
        connection
            .execute(
                "INSERT INTO paragraphs (id, chapter_id, paragraph_order, raw_json) VALUES ('paragraph-1', 'chapter-1', 0, '{}')",
                [],
            )
            .expect("paragraph should insert");
        connection
            .execute("DELETE FROM books WHERE id = 'book-1'", [])
            .expect("book should delete");
        let remaining: i64 = connection
            .query_row("SELECT COUNT(*) FROM paragraphs", [], |row| row.get(0))
            .expect("paragraph count should be readable");
        assert_eq!(remaining, 0);
    }

    #[test]
    fn migrates_existing_v1_database_to_current_schema_without_data_loss() {
        let connection = Connection::open_in_memory().expect("in-memory database should open");
        connection
            .execute_batch(MIGRATION_V1)
            .expect("v1 schema should be available");
        connection
            .execute(
                "INSERT INTO books (id, title, raw_json) VALUES ('book-1', 'Keep me', '{}')",
                [],
            )
            .expect("existing content should insert");
        connection
            .execute_batch("PRAGMA user_version = 1;")
            .expect("test should simulate v1 database");

        run(&connection).expect("v1 database should migrate to current schema");
        let title: String = connection
            .query_row("SELECT title FROM books WHERE id = 'book-1'", [], |row| {
                row.get(0)
            })
            .expect("existing book should remain");
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("schema version should be readable");
        assert_eq!(title, "Keep me");
        assert_eq!(version, DATABASE_SCHEMA_VERSION);
    }
}
