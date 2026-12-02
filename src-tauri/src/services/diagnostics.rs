//! Small, privacy-preserving diagnostics log for support and crash recovery.
//! It records lifecycle/health events only; callers must never send secrets or
//! manuscript content here.

use serde::Serialize;
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const LOG_FILE: &str = "feather-diagnostics.jsonl";

fn log_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join(LOG_FILE))
}

fn timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or_default()
}

pub fn record(app: &AppHandle, level: &str, event: &str, detail: &str) -> Result<(), String> {
    let path = log_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let entry = json!({
        "timestamp": timestamp(),
        "level": level,
        "event": event,
        "detail": detail.chars().take(500).collect::<String>(),
        "appVersion": env!("CARGO_PKG_VERSION")
    });
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    writeln!(file, "{}", entry).map_err(|error| error.to_string())
}

#[derive(Debug, Serialize)]
pub struct DiagnosticsStatus {
    pub path: String,
    pub exists: bool,
    pub bytes: u64,
}

pub fn status(app: &AppHandle) -> Result<DiagnosticsStatus, String> {
    let path = log_path(app)?;
    let metadata = fs::metadata(&path).ok();
    Ok(DiagnosticsStatus {
        path: path.to_string_lossy().to_string(),
        exists: metadata.is_some(),
        bytes: metadata.map(|value| value.len()).unwrap_or_default(),
    })
}

pub fn clear(app: &AppHandle) -> Result<(), String> {
    let path = log_path(app)?;
    if path.exists() {
        fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    Ok(())
}
