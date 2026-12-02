//! SQLite repositories.
//!
//! Repositories are the persistence-facing domain boundary. They accept an
//! existing connection or transaction and never open connections themselves;
//! transaction orchestration remains in `SqliteRepository`.
pub mod alignment;
pub mod audit;
pub mod books;
pub mod chapters;
pub mod imports;
pub mod models;
pub mod paragraphs;
pub mod workspace;
