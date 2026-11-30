use std::fs;
use std::path::{Path, PathBuf};

pub fn write_rolling_snapshot(parent: &Path, content: &str, bucket: u64, keep: usize) {
    let snapshot_dir = parent.join("snapshots");
    if fs::create_dir_all(&snapshot_dir).is_err() {
        return;
    }
    let snapshot = snapshot_dir.join(format!("feather-snap-{}.json", bucket));
    if !snapshot.exists() {
        let _ = fs::write(&snapshot, content);
    }
    if let Ok(entries) = fs::read_dir(&snapshot_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|item| item.path()))
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("json"))
            .collect();
        files.sort();
        while files.len() > keep {
            let oldest = files.remove(0);
            let _ = fs::remove_file(oldest);
        }
    }
}

pub fn write_to_drive(filename: &str, content: &str) -> Result<String, String> {
    let target_dir = PathBuf::from("R:\\feather-backups");
    fs::create_dir_all(&target_dir)
        .map_err(|error| format!("Cannot access R:\\ drive: {}", error))?;
    let full_path = target_dir.join(filename);
    fs::write(&full_path, content).map_err(|error| error.to_string())?;
    Ok(full_path.to_string_lossy().to_string())
}
