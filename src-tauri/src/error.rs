use ryvexel_db::DbError;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub details: Option<String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, details: Option<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details,
        }
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new("INVALID_ARGUMENT", message, None)
    }

    pub fn database(err: DbError) -> Self {
        let code = err.code().to_string();
        let details = Some(err.to_string());
        let message = match err.code() {
            "INVALID_ARGUMENT" => "The submitted settings are not valid.".to_string(),
            "DATABASE_INTEGRITY_FAILED" => {
                "The local database failed an integrity check.".to_string()
            }
            "DATABASE_MIGRATION_FAILED" => "The local database could not be migrated.".to_string(),
            _ => "The local database is unavailable.".to_string(),
        };
        Self::new(code, message, details)
    }
}

impl From<DbError> for AppError {
    fn from(value: DbError) -> Self {
        Self::database(value)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(value: rusqlite::Error) -> Self {
        Self::database(DbError::from(value))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}
