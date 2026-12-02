//! Domain services for the native workspace boundary.
//!
//! Each module owns one concern and accepts a SQLite connection supplied by
//! the repository transaction. Services do not open connections or know about
//! Tauri; that keeps them reusable in commands, migrations, and unit tests.
pub mod alignment;
pub mod backups;
pub mod books;
pub mod chapters;
pub mod diagnostics;
pub mod imports;
pub mod migrations;
pub mod paragraphs;
pub mod queries;
pub mod secrets;
pub mod transactions;
