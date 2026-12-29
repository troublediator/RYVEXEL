use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::PathError;

const MAX_PATH_LEN: usize = 4096;

pub fn validate_directory_root(input: &str) -> Result<PathBuf, PathError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(PathError::Invalid("directory path is empty".into()));
    }
    if trimmed.len() > MAX_PATH_LEN {
        return Err(PathError::Invalid("directory path is too long".into()));
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(PathError::Invalid(
            "directory path contains control characters".into(),
        ));
    }

    if crate::safety::has_namespace_prefix(trimmed) {
        return Err(PathError::Invalid(
            "UNC and device paths are rejected".into(),
        ));
    }
    crate::safety::check_host_syntax(trimmed)?;

    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(PathError::Invalid(
            "directory path must be absolute".into(),
        ));
    }
    if path.components().any(|component| component == Component::ParentDir) {
        return Err(PathError::Invalid(
            "directory path must not contain parent-directory segments".into(),
        ));
    }

    crate::safety::reject_symlink_components(path)?;
    let metadata = fs::symlink_metadata(path).map_err(|err| {
        PathError::NotDirectory(format!("{} ({err})", path.display()))
    })?;
    if metadata.file_type().is_symlink() {
        return Err(PathError::Invalid(
            "selected root is a symlink; choose the real directory instead".into(),
        ));
    }
    if !metadata.is_dir() {
        return Err(PathError::NotDirectory(path.display().to_string()));
    }
    fs::read_dir(path).map_err(|err| {
        PathError::NotDirectory(format!("{} ({err})", path.display()))
    })?;
    Ok(path.to_path_buf())
}
