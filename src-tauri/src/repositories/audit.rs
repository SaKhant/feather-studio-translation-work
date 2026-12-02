use rusqlite::{Connection, params};

pub struct AuditRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> AuditRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn record(
        &self,
        entity_type: &str,
        entity_id: &str,
        action: &str,
        details_json: &str,
        created_at: i64,
    ) -> Result<(), String> {
        self.connection
            .execute(
                "INSERT INTO audit_log (entity_type, entity_id, action, details_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![entity_type, entity_id, action, details_json, created_at],
            )
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}
