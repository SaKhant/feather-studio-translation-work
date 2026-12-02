use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

pub fn write_rolling_snapshot(
    parent: &Path,
    content: &str,
    bucket: u64,
    keep: usize,
) -> Result<(), String> {
    let snapshot_dir = parent.join("snapshots");
    fs::create_dir_all(&snapshot_dir).map_err(|error| error.to_string())?;
    let snapshot = snapshot_dir.join(format!("feather-snap-{}.json", bucket));
    if !snapshot.exists() {
        let temporary = snapshot_dir.join(format!(".feather-snap-{}.tmp", bucket));
        fs::write(&temporary, content).map_err(|error| error.to_string())?;
        OpenOptions::new()
            .read(true)
            .open(&temporary)
            .and_then(|file| file.sync_all())
            .map_err(|error| error.to_string())?;
        fs::rename(&temporary, &snapshot).map_err(|error| error.to_string())?;
    }
    if let Ok(entries) = fs::read_dir(&snapshot_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|item| item.path()))
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("json"))
            .collect();
        files.sort();
        while files.len() > keep {
            let oldest = files.remove(0);
            fs::remove_file(oldest).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub fn write_to_drive(filename: &str, content: &str) -> Result<String, String> {
    serde_json::from_str::<serde_json::Value>(content)
        .map_err(|error| format!("Refusing to back up invalid JSON: {}", error))?;
    let requested = Path::new(filename);
    let safe_name = requested
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name == filename)
        .ok_or_else(|| "Backup filename must be a single safe file name".to_string())?;
    let target_dir = PathBuf::from("R:\\feather-backups");
    fs::create_dir_all(&target_dir)
        .map_err(|error| format!("Cannot access R:\\ drive: {}", error))?;
    let full_path = target_dir.join(safe_name);
    let temporary = target_dir.join(format!(".{}.tmp", safe_name));
    fs::write(&temporary, content).map_err(|error| error.to_string())?;
    OpenOptions::new()
        .read(true)
        .open(&temporary)
        .and_then(|file| file.sync_all())
        .map_err(|error| error.to_string())?;
    let previous = PathBuf::from(format!("{}.bak", full_path.to_string_lossy()));
    let had_existing = full_path.exists();
    if had_existing {
        if previous.exists() {
            fs::remove_file(&previous).map_err(|error| error.to_string())?;
        }
        fs::rename(&full_path, &previous).map_err(|error| error.to_string())?;
    }
    if let Err(error) = fs::rename(&temporary, &full_path) {
        if had_existing && previous.exists() {
            let _ = fs::rename(&previous, &full_path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(full_path.to_string_lossy().to_string())
}
