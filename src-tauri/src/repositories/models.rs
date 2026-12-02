use crate::services::transactions::ChapterInput;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct AccountScopeRequest {
    pub account_id: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateBookRequest {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub raw_json: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBookRequest {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub raw_json: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateChapterRequest {
    pub book_id: String,
    pub chapter: ChapterInput,
}

#[derive(Debug, Deserialize)]
pub struct UpdateChapterRequest {
    pub book_id: String,
    pub chapter: ChapterInput,
}

#[derive(Debug, Deserialize)]
pub struct DeleteBookRequest {
    pub book_id: String,
}

#[derive(Debug, Deserialize)]
pub struct DeleteChapterRequest {
    pub book_id: String,
    pub chapter_id: String,
}

#[derive(Debug, Deserialize)]
pub struct SecretRequest {
    pub account_id: String,
    #[serde(default)]
    pub secret: String,
}

#[derive(Debug, Deserialize)]
pub struct StartJobRequest {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub total: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateJobRequest {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub loaded: i64,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub error: String,
}
