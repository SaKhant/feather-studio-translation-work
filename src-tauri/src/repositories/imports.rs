use crate::services::imports as import_service;
use rusqlite::Connection;

pub struct ImportRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> ImportRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn record(
        &self,
        source_kind: &str,
        source_name: &str,
        chapter_count: i64,
        paragraph_count: i64,
        created_at: i64,
    ) -> Result<(), String> {
        import_service::record(
            self.connection,
            source_kind,
            source_name,
            chapter_count,
            paragraph_count,
            created_at,
        )
    }
}
