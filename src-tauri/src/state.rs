use crate::storage::{SettingsRepository, WorkspaceRepository};
use tauri::AppHandle;

pub struct AppState {
    pub app: AppHandle,
    pub workspace: WorkspaceRepository,
    pub settings: SettingsRepository,
}

impl AppState {
    pub fn for_app(app: &AppHandle) -> Result<Self, String> {
        Ok(Self {
            app: app.clone(),
            workspace: WorkspaceRepository::for_app(app)?,
            settings: SettingsRepository::for_app(app)?,
        })
    }
}
