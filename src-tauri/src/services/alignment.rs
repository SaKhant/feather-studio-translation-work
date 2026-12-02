use rusqlite::{Connection, params};

pub fn record(
    connection: &Connection,
    chapter_id: &str,
    strategy: &str,
    pair_count: i64,
    updated_at: i64,
) -> Result<(), String> {
    if chapter_id.trim().is_empty() {
        return Err("Alignment chapter id cannot be empty".to_string());
    }
    if strategy.trim().is_empty() {
        return Err("Alignment strategy cannot be empty".to_string());
    }
    if pair_count < 0 {
        return Err("Alignment pair count cannot be negative".to_string());
    }
    connection
        .execute(
            "INSERT INTO alignment_runs (chapter_id, strategy, pair_count, updated_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(chapter_id) DO UPDATE SET strategy=excluded.strategy, pair_count=excluded.pair_count, updated_at=excluded.updated_at",
            params![chapter_id, strategy, pair_count, updated_at],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}
