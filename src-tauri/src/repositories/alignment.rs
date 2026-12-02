use crate::services::alignment as alignment_service;
use rusqlite::Connection;

pub struct AlignmentRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> AlignmentRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn record(
        &self,
        chapter_id: &str,
        strategy: &str,
        pair_count: i64,
        updated_at: i64,
    ) -> Result<(), String> {
        alignment_service::record(
            self.connection,
            chapter_id,
            strategy,
            pair_count,
            updated_at,
        )
    }
}
