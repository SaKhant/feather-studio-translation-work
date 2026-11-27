use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;

fn workspace_file_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("feather-workspace.json"))
}

#[tauri::command]
fn save_workspace_json(app: tauri::AppHandle, content: String) -> Result<String, String> {
    let path = workspace_file_path(&app)?;
    fs::write(&path, &content).map_err(|e| e.to_string())?;

    if let Some(parent) = path.parent() {
        let snap_dir = parent.join("snapshots");
        let _ = fs::create_dir_all(&snap_dir);
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        // Save rolling snapshot every ~5 minutes and keep newest 5
        let bucket = secs / 300;
        let snap_file = snap_dir.join(format!("feather-snap-{}.json", bucket));
        if !snap_file.exists() {
            let _ = fs::write(&snap_file, &content);
            if let Ok(entries) = fs::read_dir(&snap_dir) {
                let mut files: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|x| x.path()))
                    .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
                    .collect();
                files.sort();
                while files.len() > 5 {
                    let oldest = files.remove(0);
                    let _ = fs::remove_file(oldest);
                }
            }
        }
    }
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
fn load_workspace_json(app: tauri::AppHandle) -> Result<String, String> {
    let path = workspace_file_path(&app)?;
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_backup_to_drive(filename: String, content: String) -> Result<String, String> {
    let target_dir = PathBuf::from("R:\\feather-backups");
    fs::create_dir_all(&target_dir).map_err(|e| format!("Cannot access R:\\ drive: {}", e))?;
    let full_path = target_dir.join(&filename);
    fs::write(&full_path, content).map_err(|e| e.to_string())?;
    Ok(full_path.to_string_lossy().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            save_workspace_json,
            load_workspace_json,
            save_backup_to_drive
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
