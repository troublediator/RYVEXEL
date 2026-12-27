use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::PathError;
use crate::metadata::is_symlink_or_reparse;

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
    if is_symlink_or_reparse(&metadata) {
        return Err(PathError::Invalid(
            "selected root is a symbolic link or NTFS reparse point; choose a real directory instead".into(),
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
