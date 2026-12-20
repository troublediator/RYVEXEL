use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database is unavailable: {0}")]
    Unavailable(String),
    #[error("database integrity check failed: {0}")]
    Integrity(String),
    #[error("migration failed: {0}")]
    Migration(String),
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

impl DbError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable(_) => "DATABASE_UNAVAILABLE",
            Self::Integrity(_) => "DATABASE_INTEGRITY_FAILED",
            Self::Migration(_) => "DATABASE_MIGRATION_FAILED",
            Self::InvalidSettings(_) => "INVALID_ARGUMENT",
            Self::Sqlite(_) => "DATABASE_ERROR",
            Self::Io(_) => "DATABASE_IO_ERROR",
        }
    }
}
