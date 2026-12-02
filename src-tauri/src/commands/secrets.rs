use super::error::{CommandResult, map_result};
use crate::repositories::models::SecretRequest;
use crate::services::secrets;

#[tauri::command]
pub fn save_secret(request: SecretRequest) -> CommandResult<()> {
    map_result(
        "secrets.save",
        secrets::save(&request.account_id, &request.secret),
    )
}

#[tauri::command]
pub fn load_secret(request: SecretRequest) -> CommandResult<Option<String>> {
    map_result("secrets.load", secrets::load(&request.account_id))
}

#[tauri::command]
pub fn delete_secret(request: SecretRequest) -> CommandResult<()> {
    map_result("secrets.delete", secrets::remove(&request.account_id))
}
