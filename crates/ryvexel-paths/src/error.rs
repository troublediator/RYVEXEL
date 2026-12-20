use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathError {
    #[error("invalid path: {0}")]
    Invalid(String),
    #[error("path is not an accessible directory: {0}")]
    NotDirectory(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

impl PathError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "INVALID_ARGUMENT",
            Self::NotDirectory(_) => "PATH_NOT_ACCESSIBLE",
            Self::Io(_) => "PATH_IO_ERROR",
        }
    }
}
