use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::PathError;
use crate::metadata::is_symlink_or_reparse;

const MAX_PATH_LEN: usize = 4096;

pub fn validate_absolute_path(input: &str) -> Result<PathBuf, PathError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(PathError::Invalid("path is empty".into()));
    }
    if trimmed.len() > MAX_PATH_LEN {
        return Err(PathError::Invalid("path is too long".into()));
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(PathError::Invalid(
            "path contains control characters".into(),
        ));
    }
    if trimmed.starts_with("\\\\") || trimmed.starts_with("//") {
        return Err(PathError::Invalid(
            "UNC and device paths are rejected".into(),
        ));
    }
    if trimmed.len() >= 4 && trimmed.as_bytes()[1] == b':' && trimmed.contains("\\\\?\\") {
        return Err(PathError::Invalid("device paths are rejected".into()));
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(PathError::Invalid("path must be absolute".into()));
    }
    if path
        .components()
        .any(|component| component == Component::ParentDir)
    {
        return Err(PathError::Invalid(
            "path must not contain parent-directory segments".into(),
        ));
    }
    Ok(path.to_path_buf())
}

pub fn validate_existing_file(input: &str) -> Result<PathBuf, PathError> {
    let path = validate_absolute_path(input)?;
    reject_symlink_components(&path)?;
    let metadata = fs::symlink_metadata(&path)
        .map_err(|err| PathError::NotDirectory(format!("{} ({err})", path.display())))?;
    if is_symlink_or_reparse(&metadata) {
        return Err(PathError::Invalid(
            "symbolic links and NTFS reparse points are not followed for quarantine or deletion".into(),
        ));
    }
    if !metadata.is_file() {
        return Err(PathError::Invalid("path is not a regular file".into()));
    }
    Ok(path)
}

pub fn reject_symlink_components(path: &Path) -> Result<(), PathError> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if current.exists() {
            let metadata = fs::symlink_metadata(&current)?;
            if metadata.file_type().is_symlink() {
                return Err(PathError::Invalid(format!(
                    "path component is a symbolic link or reparse point: {}",
                    current.display()
                )));
            }
        }
    }
    Ok(())
}

pub fn path_is_within(path: &Path, root: &Path) -> bool {
    let path = normalize_for_compare(path);
    let root = normalize_for_compare(root);
    if root == "/" {
        return path.starts_with('/');
    }
    path == root || path.starts_with(&(root.clone() + "/"))
}

pub fn is_protected_path(path: &Path, extra_roots: &[PathBuf]) -> bool {
    let normalized = normalize_for_compare(path);
    for root in protected_roots()
        .into_iter()
        .chain(extra_roots.iter().cloned())
    {
        let protected = normalize_for_compare(&root);
        if protected == "/" {
            if normalized == "/" {
                return true;
            }
            continue;
        }
        if normalized == protected || normalized.starts_with(&(protected + "/")) {
            return true;
        }
    }
    false
}

fn protected_roots() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/"),
        PathBuf::from("/bin"),
        PathBuf::from("/sbin"),
        PathBuf::from("/usr"),
        PathBuf::from("/etc"),
        PathBuf::from("/boot"),
        PathBuf::from("/lib"),
        PathBuf::from("/lib64"),
        PathBuf::from("/proc"),
        PathBuf::from("/sys"),
        PathBuf::from("/dev"),
        PathBuf::from("/root"),
        PathBuf::from("/var"),
        PathBuf::from("/opt"),
        PathBuf::from("/run"),
        PathBuf::from("/srv"),
    ];
    if let Ok(windir) = std::env::var("WINDIR") {
        let windir = PathBuf::from(windir);
        roots.push(windir.join("System32"));
        roots.push(windir.join("SysWOW64"));
        roots.push(windir);
    } else {
        roots.push(PathBuf::from("C:\\Windows\\System32"));
        roots.push(PathBuf::from("C:\\Windows\\SysWOW64"));
        roots.push(PathBuf::from("C:\\Windows"));
    }
    roots.push(PathBuf::from("C:\\Program Files"));
    roots.push(PathBuf::from("C:\\Program Files (x86)"));
    roots.push(PathBuf::from("C:\\Program Files\\WindowsApps"));
    roots.push(PathBuf::from("C:\\ProgramData"));
    roots.push(PathBuf::from("C:\\System Volume Information"));
    roots.push(PathBuf::from("C:\\$Recycle.Bin"));
    roots.push(PathBuf::from("C:\\Recovery"));
    roots.push(PathBuf::from("C:\\PerfLogs"));
    roots.push(PathBuf::from("C:\\Boot"));
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let profile = PathBuf::from(profile);
        roots.push(profile.join("Documents"));
        roots.push(profile.join("Desktop"));
        roots.push(profile.join("Downloads"));
        roots.push(profile.join("Pictures"));
        roots.push(profile.join("Videos"));
        roots.push(profile.join("Music"));
    }
    // Always protect Public media folders (and when USERPROFILE is unset these
    // also stand in for the usual user-data roots in tests and CI).
    roots.push(PathBuf::from("C:\\Users\\Public\\Documents"));
    roots.push(PathBuf::from("C:\\Users\\Public\\Pictures"));
    roots.push(PathBuf::from("C:\\Users\\Public\\Videos"));
    roots.push(PathBuf::from("C:\\Users\\Public\\Music"));
    roots.push(PathBuf::from("C:\\Users\\Public\\Desktop"));
    roots.push(PathBuf::from("C:\\Users\\Public\\Downloads"));
    roots
}

fn normalize_for_compare(path: &Path) -> String {
    let mut value = path.to_string_lossy().replace('\\', "/");
    while value.contains("//") {
        value = value.replace("//", "/");
    }
    if value.len() > 1 {
        value = value.trim_end_matches('/').to_string();
    }
    #[cfg(windows)]
    {
        value.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        value
    }
}
