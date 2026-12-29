use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::PathError;

const MAX_PATH_LEN: usize = 4096;

const WINDOWS_USER_FOLDERS: &[&str] =
    &["documents", "desktop", "downloads", "pictures", "videos", "music"];

/// Top-level folders that Windows owns on every drive.
const WINDOWS_DRIVE_FOLDERS: &[&str] = &[
    "$recycle.bin",
    "system volume information",
    "recovery",
    "boot",
    "efi",
    "windowsapps",
    "$winreagent",
    "$windows.~bt",
    "$windows.~ws",
    "config.msi",
];

const WINDOWS_ROOT_FILES: &[&str] = &[
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    "bootmgr",
    "bootnxt",
    "dumpstack.log",
    "dumpstack.log.tmp",
];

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
    if has_namespace_prefix(trimmed) {
        return Err(PathError::Invalid(
            "UNC and device paths are rejected".into(),
        ));
    }
    if trimmed.len() >= 4 && trimmed.as_bytes()[1] == b':' && trimmed.contains("\\\\?\\") {
        return Err(PathError::Invalid("device paths are rejected".into()));
    }
    check_host_syntax(trimmed)?;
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

/// `\\server`, `//server`, `\/server`, `/\server`, `\\?\`, `\\.\` and `\??\`.
pub(crate) fn has_namespace_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    let separator = |byte: u8| byte == b'\\' || byte == b'/';
    if bytes.len() >= 2 && separator(bytes[0]) && separator(bytes[1]) {
        return true;
    }
    value.replace('/', "\\").starts_with("\\??\\")
}

pub(crate) fn check_host_syntax(value: &str) -> Result<(), PathError> {
    if cfg!(windows) {
        validate_windows_path_syntax(value)?;
    }
    Ok(())
}

/// Lexical checks for a drive-letter path. These reject spellings that Win32
/// silently rewrites or redirects, so the checked text names the real object.
/// The function is pure so that it can be tested on every host.
pub fn validate_windows_path_syntax(value: &str) -> Result<(), PathError> {
    if has_namespace_prefix(value) {
        return Err(PathError::Invalid(
            "UNC and device paths are rejected".into(),
        ));
    }
    let bytes = value.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || !(bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return Err(PathError::Invalid(
            "path must be an absolute drive-letter path".into(),
        ));
    }
    for part in value[3..].split(['\\', '/']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(PathError::Invalid(
                "path must not contain parent-directory segments".into(),
            ));
        }
        if part.contains(':') {
            return Err(PathError::Invalid(
                "alternate data streams and embedded drive letters are rejected".into(),
            ));
        }
        if part.contains(['*', '?', '"', '<', '>', '|']) {
            return Err(PathError::Invalid(
                "path contains a character that Windows does not allow".into(),
            ));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Err(PathError::Invalid(
                "path components must not end with a dot or a space".into(),
            ));
        }
        if is_reserved_windows_name(part) {
            return Err(PathError::Invalid(format!(
                "reserved Windows device name is rejected: {part}"
            )));
        }
    }
    Ok(())
}

fn is_reserved_windows_name(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_lowercase();
    if matches!(
        stem.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) {
        return true;
    }
    let Some(suffix) = stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt")) else {
        return false;
    };
    let mut chars = suffix.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('0'..='9' | '¹' | '²' | '³'), None)
    )
}

pub fn validate_existing_file(input: &str) -> Result<PathBuf, PathError> {
    let path = validate_absolute_path(input)?;
    reject_symlink_components(&path)?;
    let metadata = fs::symlink_metadata(&path)
        .map_err(|err| PathError::NotDirectory(format!("{} ({err})", path.display())))?;
    if metadata.file_type().is_symlink() {
        return Err(PathError::Invalid(
            "symbolic links are not followed for quarantine or deletion".into(),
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
        // A bare `C:` prefix names the current directory of that drive.
        if !matches!(component, Component::Normal(_)) {
            continue;
        }
        // `symlink_metadata` also sees dangling links, which `exists` misses.
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => break,
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => continue,
            Err(err) => return Err(err.into()),
        };
        if metadata.file_type().is_symlink() {
            return Err(PathError::Invalid(format!(
                "path component is a symbolic link: {}",
                current.display()
            )));
        }
    }
    Ok(())
}

pub fn path_is_within(path: &Path, root: &Path) -> bool {
    if has_parent_segment(path) || has_parent_segment(root) {
        return false;
    }
    let path = normalize_for_compare(path);
    let root = normalize_for_compare(root);
    if root.is_empty() || path.is_empty() {
        return false;
    }
    is_same_or_inside(&path, &root)
}

fn has_parent_segment(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if uses_windows_rules(&text) {
        text.split(['/', '\\']).any(|part| part == "..")
    } else {
        text.split('/').any(|part| part == "..")
    }
}

fn is_same_or_inside(path: &str, root: &str) -> bool {
    if root == "/" {
        return path.starts_with('/');
    }
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub fn is_protected_path(path: &Path, extra_roots: &[PathBuf]) -> bool {
    let roots: Vec<String> = protected_roots()
        .into_iter()
        .chain(extra_roots.iter().cloned())
        .chain(extra_roots.iter().filter_map(|root| canonical_alias(root)))
        .map(|root| normalize_for_compare(&root))
        .filter(|root| !root.is_empty())
        .collect();
    if normalized_is_protected(&normalize_for_compare(path), &roots) {
        return true;
    }
    // 8.3 short names and other aliases resolve to the long path here.
    canonical_alias(path)
        .is_some_and(|real| normalized_is_protected(&normalize_for_compare(&real), &roots))
}

fn normalized_is_protected(normalized: &str, roots: &[String]) -> bool {
    if is_protected_windows_shape(normalized) {
        return true;
    }
    roots.iter().any(|protected| {
        if protected == "/" {
            normalized == "/"
        } else {
            is_same_or_inside(normalized, protected)
        }
    })
}

fn is_protected_windows_shape(normalized: &str) -> bool {
    if !has_drive_letter(normalized) {
        return false;
    }
    let parts: Vec<&str> = normalized[2..]
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some(first) = parts.first() else {
        return true;
    };
    if WINDOWS_DRIVE_FOLDERS.contains(first) {
        return true;
    }
    if parts.len() == 1 && WINDOWS_ROOT_FILES.contains(first) {
        return true;
    }
    *first == "users" && parts.len() >= 3 && WINDOWS_USER_FOLDERS.contains(&parts[2])
}

/// Canonical form of the deepest existing ancestor plus the missing tail,
/// resolved when a Windows path may contain an 8.3 short name.
fn canonical_alias(path: &Path) -> Option<PathBuf> {
    if !cfg!(windows) || !path.is_absolute() || !path.to_string_lossy().contains('~') {
        return None;
    }
    let mut missing = Vec::new();
    let mut current = path;
    loop {
        if let Ok(real) = fs::canonicalize(current) {
            let mut real = real;
            for part in missing.iter().rev() {
                real.push(part);
            }
            return Some(real);
        }
        missing.push(current.file_name()?.to_os_string());
        current = current.parent()?;
    }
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
        PathBuf::from("/lib32"),
        PathBuf::from("/lib64"),
        PathBuf::from("/proc"),
        PathBuf::from("/sys"),
        PathBuf::from("/dev"),
        PathBuf::from("/root"),
        PathBuf::from("/var"),
        PathBuf::from("/opt"),
        PathBuf::from("/run"),
        PathBuf::from("/srv"),
        PathBuf::from("/snap"),
    ];
    let env = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| has_drive_letter(&path.to_string_lossy()))
    };
    for name in [
        "WINDIR",
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
        "ALLUSERSPROFILE",
    ] {
        if let Some(root) = env(name) {
            if let Some(real) = canonical_alias(&root) {
                roots.push(real);
            }
            roots.push(root);
        }
    }
    let mut drives = vec!["C:".to_string()];
    if let Ok(drive) = std::env::var("SystemDrive") {
        if drive.len() == 2 && has_drive_letter(&drive) && !drive.eq_ignore_ascii_case("C:") {
            drives.push(drive);
        }
    }
    for drive in drives {
        for folder in [
            "Windows",
            "Program Files",
            "Program Files (x86)",
            "ProgramData",
            "PerfLogs",
        ] {
            roots.push(PathBuf::from(format!("{drive}\\{folder}")));
        }
    }
    if let Some(profile) = env("USERPROFILE") {
        for folder in WINDOWS_USER_FOLDERS {
            roots.push(profile.join(folder));
        }
    }
    roots
}

fn has_drive_letter(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || bytes[2] == b'\\' || bytes[2] == b'/')
}

fn uses_windows_rules(value: &str) -> bool {
    cfg!(windows) || has_drive_letter(value) || value.starts_with("\\\\")
}

fn normalize_for_compare(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let windows = uses_windows_rules(&raw);
    let value = if windows {
        let mut value = raw.replace('\\', "/");
        for prefix in ["//?/", "//./", "/??/"] {
            if let Some(rest) = value.strip_prefix(prefix) {
                value = rest.to_string();
                break;
            }
        }
        value.to_lowercase()
    } else {
        raw.into_owned()
    };
    let parts: Vec<&str> = value
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(|part| {
            if windows && part != ".." {
                part.trim_end_matches(['.', ' '])
            } else {
                part
            }
        })
        .collect();
    let joined = parts.join("/");
    if value.starts_with('/') && !has_drive_letter(&joined) {
        format!("/{joined}")
    } else {
        joined
    }
}
