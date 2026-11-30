use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ParagraphInput {
    pub id: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub my: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub footnote: String,
    #[serde(default = "default_review_status")]
    pub review_status: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ChapterInput {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub chapter_order: i64,
    #[serde(default)]
    pub paragraphs: Vec<ParagraphInput>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SaveChapterRequest {
    pub book_id: String,
    pub chapter: ChapterInput,
    pub workspace_payload: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ImportChaptersRequest {
    pub book_id: String,
    pub chapters: Vec<ChapterInput>,
    pub source_kind: String,
    #[serde(default)]
    pub source_name: String,
    pub workspace_payload: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AlignmentPair {
    pub paragraph_id: String,
    pub paragraph_order: i64,
    pub burmese: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ApplyAlignmentRequest {
    pub chapter_id: String,
    pub strategy: String,
    pub pairs: Vec<AlignmentPair>,
}

fn default_review_status() -> String {
    "Draft".to_string()
}
