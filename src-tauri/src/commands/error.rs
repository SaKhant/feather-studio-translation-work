use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

pub type CommandResult<T> = Result<T, CommandError>;

pub fn map_result<T>(operation: &str, result: Result<T, String>) -> CommandResult<T> {
    result.map_err(|message| CommandError {
        code: operation.replace('.', "_"),
        message: format!("{}: {}", operation, message),
    })
}
