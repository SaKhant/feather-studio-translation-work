//! Tauri command boundary.
//!
//! Commands are grouped by domain and return the same serializable error
//! shape. The frontend keeps its existing command names while the native
//! implementation can evolve behind these typed request/response functions.

pub mod alignment;
pub mod backups;
pub mod books;
pub mod chapters;
pub mod diagnostics;
pub mod error;
pub mod imports;
pub mod jobs;
pub mod paragraphs;
pub mod secrets;
pub mod workspace;
