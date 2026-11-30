use rusqlite::{Connection, params};

pub fn record(
    connection: &Connection,
    chapter_id: &str,
    strategy: &str,
    pair_count: i64,
    updated_at: i64,
) -> Result<(), String> {
    connection
        .execute(
            "INSERT INTO alignment_runs (chapter_id, strategy, pair_count, updated_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(chapter_id) DO UPDATE SET strategy=excluded.strategy, pair_count=excluded.pair_count, updated_at=excluded.updated_at",
            params![chapter_id, strategy, pair_count, updated_at],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
