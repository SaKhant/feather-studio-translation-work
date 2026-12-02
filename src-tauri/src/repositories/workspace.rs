use crate::services::queries::WorkspaceRevisionRow;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

pub struct WorkspaceDocumentRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> WorkspaceDocumentRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn load_payload(&self) -> Result<Option<String>, String> {
        self.connection
            .query_row(
                "SELECT payload_json FROM workspace_documents WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn replace_payload(&self, content: &str, synced_at: i64) -> Result<(), String> {
        let document: Value = serde_json::from_str(content)
            .map_err(|error| format!("Cannot save invalid workspace JSON: {}", error))?;
        let schema_version = document
            .get("schemaVersion")
            .or_else(|| document.get("version"))
            .and_then(Value::as_i64)
            .unwrap_or(1);
        let app_version = text_value(document.get("appVersion"));
        let saved_at = text_value(document.get("savedAt"));
        let updated = self
            .connection
            .execute(
                "UPDATE workspace_documents SET schema_version = ?1, app_version = ?2, saved_at = ?3, payload_json = ?4, synced_at = ?5 WHERE id = 1",
                params![schema_version, app_version, saved_at, content, synced_at],
            )
            .map_err(|error| error.to_string())?;
        if updated == 0 {
            self.connection
                .execute(
                    "INSERT INTO workspace_documents (id, schema_version, app_version, saved_at, payload_json, synced_at) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                    params![schema_version, app_version, saved_at, content, synced_at],
                )
                .map_err(|error| error.to_string())?;
        }
        let scope_id = text_value(document.get("accountId"));
        self.connection
            .execute(
                "INSERT INTO workspace_revisions (scope_id, saved_at, payload_json, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![scope_id, saved_at, content, synced_at],
            )
            .map_err(|error| error.to_string())?;
        self.connection
            .execute(
                "DELETE FROM workspace_revisions WHERE scope_id = ?1 AND id NOT IN (SELECT id FROM workspace_revisions WHERE scope_id = ?1 ORDER BY created_at DESC LIMIT 20)",
                params![scope_id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn revisions(&self, scope_id: &str) -> Result<Vec<WorkspaceRevisionRow>, String> {
        let mut statement = self
            .connection
            .prepare("SELECT id, scope_id, saved_at, created_at FROM workspace_revisions WHERE scope_id = ?1 ORDER BY created_at DESC LIMIT 20")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([scope_id], |row| {
                Ok(WorkspaceRevisionRow {
                    id: row.get(0)?,
                    scope_id: row.get(1)?,
                    saved_at: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn revision_payload(
        &self,
        scope_id: &str,
        revision_id: i64,
    ) -> Result<Option<String>, String> {
        self.connection
            .query_row(
                "SELECT payload_json FROM workspace_revisions WHERE scope_id = ?1 AND id = ?2",
                params![scope_id, revision_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
    }
}

fn text_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(value)) => value.to_string(),
        Some(Value::Bool(value)) => value.to_string(),
        _ => String::new(),
    }
}
