use crate::services::{paragraphs as paragraph_service, queries::ParagraphRow};
use rusqlite::Connection;

pub struct ParagraphRepository<'connection> {
    connection: &'connection Connection,
}

impl<'connection> ParagraphRepository<'connection> {
    pub fn new(connection: &'connection Connection) -> Self {
        Self { connection }
    }

    pub fn clear(&self) -> Result<(), String> {
        paragraph_service::clear(self.connection)
    }

    pub fn insert(&self, record: &paragraph_service::ParagraphRecord<'_>) -> Result<(), String> {
        paragraph_service::insert(self.connection, record)
    }

    pub fn update(&self, update: &paragraph_service::ParagraphUpdate<'_>) -> Result<bool, String> {
        paragraph_service::update(self.connection, update)
    }

    pub fn list(&self, chapter_id: &str) -> Result<Vec<ParagraphRow>, String> {
        crate::services::queries::paragraphs(self.connection, chapter_id)
    }
}
