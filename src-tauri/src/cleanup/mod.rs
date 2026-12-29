use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use ryvexel_db::Database;
use ryvexel_paths::{
    is_protected_path, path_is_within, validate_directory_root, validate_existing_file,
    walk_directory, WalkOptions,
};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::quarantine::store_dir;

const BROWSER_MARKERS: &[&str] = &[
    "chrome", "chromium", "firefox", "mozilla", "edge", "brave", "opera",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupFile {
    pub path: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCategoryPreview {
    pub id: String,
    pub label: String,
    pub file_count: i64,
    pub total_bytes: i64,
    pub location: String,
    pub consequence: String,
    pub limitation: Option<String>,
    pub deletable: bool,
    pub files: Vec<CleanupFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPreview {
    pub id: String,
    pub root: String,
    pub categories: Vec<CleanupCategoryPreview>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub preview_id: String,
    pub files_deleted: i64,
    pub files_failed: i64,
    pub bytes_freed: i64,
    pub failed_paths: Vec<String>,
}

pub fn empty_categories() -> Vec<CleanupCategoryPreview> {
    category_templates("", Vec::new())
}

pub fn preview_cleanup(
    db: &Database,
    database_path: &str,
    root: &str,
) -> Result<CleanupPreview, AppError> {
    let trimmed = root.trim();
    if trimmed.starts_with("//") || trimmed.starts_with("\\\\") {
        return Err(AppError::invalid_argument(
            "UNC and device paths are rejected.",
        ));
    }
    let root_path = validate_directory_root(root).map_err(path_error)?;
    let extra = protected_extra(database_path);
    if is_protected_path(&root_path, &extra) {
        return Err(AppError::new(
            "PROTECTED_PATH",
            "This directory is protected. Cleanup preview is not offered for it.",
            Some(root_path.display().to_string()),
        ));
    }

    let cancel = AtomicBool::new(false);
    let mut found: Vec<(PathBuf, i64)> = Vec::new();
    let mut stamps: HashMap<String, String> = HashMap::new();
    walk_directory(
        root,
        &WalkOptions::default(),
        &cancel,
        |item| {
            if item.skip_reason.is_some() {
                return;
            }
            if item.metadata.is_symlink || item.metadata.is_dir {
                return;
            }
            let path = PathBuf::from(&item.metadata.path);
            if !path_is_within(&path, &root_path) {
                return;
            }
            if category_index(&path).is_none() || is_protected_path(&path, &extra) {
                return;
            }
            if let Some(modified) = item.metadata.modified_at_fs {
                stamps.insert(item.metadata.path, modified);
            }
            found.push((path, item.metadata.size_bytes as i64));
        },
        |_| {},
    )
    .map_err(path_error)?;

    let categories = classify(&root_path, found);
    let preview_body = serde_json::json!({
        "root": root_path.to_string_lossy(),
        "categories": categories,
        "modified": stamps,
    });
    let id = db.insert_cleanup_history("preview", &preview_body.to_string(), "previewed")?;
    Ok(CleanupPreview {
        id,
        root: root_path.to_string_lossy().into_owned(),
        categories,
        notes: preview_notes(),
    })
}

pub fn execute_cleanup(
    db: &Database,
    database_path: &str,
    preview_id: &str,
    confirmed_paths: &[String],
    confirmed: bool,
) -> Result<CleanupResult, AppError> {
    if !confirmed {
        return Err(AppError::new(
            "CONFIRMATION_REQUIRED",
            "Cleanup deletion requires confirmation of the preview list.",
            None,
        ));
    }
    if confirmed_paths.is_empty() {
        return Err(AppError::invalid_argument(
            "No confirmed paths were submitted.",
        ));
    }

    let (category, preview_json) = db
        .get_cleanup_preview(preview_id)?
        .ok_or_else(|| AppError::invalid_argument("Cleanup preview was not found."))?;
    if category != "preview" {
        return Err(AppError::invalid_argument("Cleanup preview was not found."));
    }
    if db.cleanup_status(preview_id)?.as_deref() != Some("previewed") {
        return Err(AppError::new(
            "PREVIEW_USED",
            "This cleanup preview was already executed. Create a new preview.",
            None,
        ));
    }
    let body: serde_json::Value = serde_json::from_str(&preview_json).map_err(|err| {
        AppError::new(
            "INTERNAL",
            "Stored cleanup preview could not be read.",
            Some(err.to_string()),
        )
    })?;
    let root = body
        .get("root")
        .and_then(|value| value.as_str())
        .ok_or_else(|| AppError::new("INTERNAL", "Stored cleanup preview has no root.", None))?;
    let root_path = validate_directory_root(root).map_err(path_error)?;
    let categories: Vec<CleanupCategoryPreview> = serde_json::from_value(
        body.get("categories")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([])),
    )
    .map_err(|err| {
        AppError::new(
            "INTERNAL",
            "Stored cleanup categories could not be read.",
            Some(err.to_string()),
        )
    })?;

    let stamps: HashMap<String, String> = body
        .get("modified")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let mut allowed = HashSet::new();
    for category in &categories {
        if !category.deletable {
            continue;
        }
        for file in &category.files {
            allowed.insert(file.path.clone());
        }
    }

    let extra = protected_extra(database_path);
    for path in confirmed_paths {
        let absolute = ryvexel_paths::validate_absolute_path(path).map_err(path_error)?;
        if !allowed.contains(path) {
            return Err(AppError::invalid_argument(
                "A submitted path was not in the confirmed preview.",
            ));
        }
        if !path_is_within(&absolute, &root_path) {
            return Err(AppError::invalid_argument(
                "A submitted path is outside the preview root.",
            ));
        }
        if is_protected_path(&absolute, &extra) {
            return Err(AppError::new(
                "PROTECTED_PATH",
                "Protected paths are not deleted.",
                Some(path.clone()),
            ));
        }
    }

    let expected_sizes: std::collections::HashMap<String, i64> = categories
        .iter()
        .flat_map(|category| {
            category
                .files
                .iter()
                .map(|file| (file.path.clone(), file.size_bytes))
        })
        .collect();

    let mut deleted = 0_i64;
    let mut failed = 0_i64;
    let mut bytes = 0_i64;
    let mut failed_paths = Vec::new();

    let mut seen = HashSet::new();
    for path in confirmed_paths {
        if !seen.insert(path) {
            continue;
        }
        match delete_one(path, &root_path, &allowed, &extra, &expected_sizes, &stamps) {
            Ok(size) => {
                deleted += 1;
                bytes += size;
            }
            Err(_) => {
                failed += 1;
                failed_paths.push(path.clone());
            }
        }
    }

    let result = CleanupResult {
        preview_id: preview_id.to_string(),
        files_deleted: deleted,
        files_failed: failed,
        bytes_freed: bytes,
        failed_paths,
    };
    db.finish_cleanup_history(
        preview_id,
        &serde_json::to_string(&result).unwrap_or_else(|_| "{}".into()),
        bytes,
        deleted,
        failed,
        if failed == 0 { "completed" } else { "partial" },
    )?;
    Ok(result)
}

fn delete_one(
    path: &str,
    root: &Path,
    allowed: &HashSet<String>,
    extra: &[PathBuf],
    expected_sizes: &HashMap<String, i64>,
    stamps: &HashMap<String, String>,
) -> Result<i64, AppError> {
    if !allowed.contains(path) {
        return Err(AppError::invalid_argument(
            "Path was not in the confirmed preview.",
        ));
    }
    let checked = validate_existing_file(path).map_err(path_error)?;
    if !path_is_within(&checked, root) {
        return Err(AppError::invalid_argument(
            "Path is outside the preview root.",
        ));
    }
    if is_protected_path(&checked, extra) {
        return Err(AppError::new(
            "PROTECTED_PATH",
            "Protected paths are not deleted.",
            Some(checked.display().to_string()),
        ));
    }
    let metadata = fs::symlink_metadata(&checked).map_err(io_error)?;
    let size = metadata.len() as i64;
    if let Some(expected) = stamps.get(path) {
        let current = ryvexel_paths::collect_metadata(&checked, &metadata).modified_at_fs;
        if current.as_ref() != Some(expected) {
            return Err(AppError::new(
                "PATH_CHANGED",
                "The file was modified after the cleanup preview, so it was not deleted.",
                Some(checked.display().to_string()),
            ));
        }
    }
    if let Some(expected) = expected_sizes.get(path) {
        if *expected != size {
            return Err(AppError::new(
                "PATH_CHANGED",
                "The file size no longer matches the cleanup preview, so it was not deleted.",
                Some(checked.display().to_string()),
            ));
        }
    }
    fs::remove_file(&checked).map_err(io_error)?;
    Ok(size)
}

fn classify(root: &Path, files: Vec<(PathBuf, i64)>) -> Vec<CleanupCategoryPreview> {
    let mut buckets: Vec<Vec<CleanupFile>> = vec![Vec::new(); 8];
    for (path, size) in files {
        if let Some(index) = category_index(&path) {
            buckets[index].push(CleanupFile {
                path: path.to_string_lossy().into_owned(),
                size_bytes: size,
            });
        }
    }
    let location = root.to_string_lossy().into_owned();
    category_templates(&location, buckets)
}

fn category_index(path: &Path) -> Option<usize> {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let lowered = path
        .parent()
        .unwrap_or(path)
        .to_string_lossy()
        .to_ascii_lowercase()
        .replace('\\', "/");

    if ext == "dmp" || ext == "mdmp" {
        return Some(6);
    }
    if ext == "msi" || ext == "msix" {
        return Some(5);
    }
    if ext == "log" {
        return Some(3);
    }
    if ext == "tmp" || ext == "temp" {
        return Some(0);
    }
    let components: Vec<&str> = lowered.split('/').collect();
    let has_cache = components
        .iter()
        .any(|part| *part == "cache" || *part == "caches");
    if has_cache
        && components.iter().any(|part| {
            BROWSER_MARKERS
                .iter()
                .any(|marker| path_component_is_browser(part, marker))
        })
    {
        return Some(1);
    }
    if has_cache {
        return Some(2);
    }
    None
}

fn path_component_is_browser(component: &str, marker: &str) -> bool {
    component
        .split(['-', '.', '_'])
        .any(|token| token == marker)
}

fn category_templates(
    location: &str,
    buckets: Vec<Vec<CleanupFile>>,
) -> Vec<CleanupCategoryPreview> {
    let specs = [
        (
            "temporary_files",
            "Temporary Files",
            "Removes files whose names end in .tmp or .temp.",
            None,
            true,
        ),
        (
            "browser_cache",
            "Browser Cache",
            "Removes cache files under a browser cache folder that was actually found.",
            None,
            true,
        ),
        (
            "application_cache",
            "Application Cache",
            "Removes files under a cache folder that was actually found.",
            None,
            true,
        ),
        (
            "logs",
            "Logs",
            "Removes files whose names end in .log.",
            None,
            true,
        ),
        (
            "recycle_bin",
            "Recycle Bin",
            "This build does not empty the recycle bin.",
            Some(
                "Recycle Bin cleanup needs the documented Windows APIs and is not performed here.",
            ),
            false,
        ),
        (
            "old_installers",
            "Old Installers",
            "Removes installer files whose names end in .msi or .msix.",
            None,
            true,
        ),
        (
            "crash_dumps",
            "Crash Dumps",
            "Removes files whose names end in .dmp or .mdmp.",
            None,
            true,
        ),
        (
            "temporary_update_files",
            "Temporary Update Files",
            "System update files are not deleted by this application.",
            Some("Temporary update files stay listed as not deleted by this application."),
            false,
        ),
    ];

    specs
        .into_iter()
        .enumerate()
        .map(|(index, (id, label, consequence, limitation, deletable))| {
            let files = buckets.get(index).cloned().unwrap_or_default();
            let files = if deletable { files } else { Vec::new() };
            let total_bytes = files.iter().map(|file| file.size_bytes).sum();
            CleanupCategoryPreview {
                id: id.into(),
                label: label.into(),
                file_count: files.len() as i64,
                total_bytes,
                location: if files.is_empty() {
                    String::new()
                } else {
                    location.to_string()
                },
                consequence: consequence.into(),
                limitation: limitation.map(str::to_string),
                deletable,
                files,
            }
        })
        .collect()
}

fn preview_notes() -> Vec<String> {
    vec![
        "Preview lists only files found in the selected directory.".into(),
        "Empty categories stay empty until a real scan finds files.".into(),
        "Deletion happens only for paths confirmed from this preview.".into(),
    ]
}

fn protected_extra(database_path: &str) -> Vec<PathBuf> {
    let store = store_dir(database_path);
    let mut extra = vec![store];
    if let Some(parent) = Path::new(database_path).parent() {
        extra.push(parent.to_path_buf());
    }
    extra
}

fn path_error(err: ryvexel_paths::PathError) -> AppError {
    AppError::new(
        err.code(),
        "The path did not pass the safety check.",
        Some(err.to_string()),
    )
}

fn io_error(err: std::io::Error) -> AppError {
    AppError::new(
        "PATH_IO_ERROR",
        "The file operation failed.",
        Some(err.to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Database, String) {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db").join("ryvexel.sqlite");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let db = Database::open(&db_path).unwrap();
        (dir, db, db_path.to_string_lossy().into_owned())
    }

    #[test]
    fn empty_directory_preview_keeps_categories_empty() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("empty");
        fs::create_dir(&root).unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        assert!(preview
            .categories
            .iter()
            .all(|category| category.file_count == 0));
        assert!(preview
            .categories
            .iter()
            .all(|category| category.total_bytes == 0));
    }

    #[test]
    fn preview_finds_real_temp_files_and_deletes_nothing() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("scan");
        fs::create_dir(&root).unwrap();
        let temp_file = root.join("cache.tmp");
        fs::write(&temp_file, b"abcd").unwrap();
        fs::write(root.join("keep.txt"), b"keep").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        let temps = preview
            .categories
            .iter()
            .find(|category| category.id == "temporary_files")
            .unwrap();
        assert_eq!(temps.file_count, 1);
        assert_eq!(temps.total_bytes, 4);
        assert_eq!(temps.location, root.to_string_lossy());
        assert!(!temps.consequence.is_empty());
        let logs = preview
            .categories
            .iter()
            .find(|category| category.id == "logs")
            .unwrap();
        assert_eq!(logs.file_count, 0);
        assert!(temp_file.exists());
        assert!(root.join("keep.txt").exists());
    }

    #[test]
    fn execute_deletes_only_confirmed_preview_paths() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("scan");
        fs::create_dir(&root).unwrap();
        let temp_file = root.join("old.tmp");
        let keep = root.join("keep.txt");
        fs::write(&temp_file, b"temp").unwrap();
        fs::write(&keep, b"keep").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        let confirmed = vec![temp_file.to_string_lossy().into_owned()];
        assert!(execute_cleanup(&db, &db_path, &preview.id, &confirmed, false).is_err());
        let outsider = vec![keep.to_string_lossy().into_owned()];
        assert!(execute_cleanup(&db, &db_path, &preview.id, &outsider, true).is_err());
        assert!(keep.exists());
        assert!(temp_file.exists());
        assert!(execute_cleanup(
            &db,
            &db_path,
            &preview.id,
            &["/tmp/../etc/passwd".into()],
            true
        )
        .is_err());
        let result = execute_cleanup(&db, &db_path, &preview.id, &confirmed, true).unwrap();
        assert_eq!(result.files_deleted, 1);
        assert!(!temp_file.exists());
        assert!(keep.exists());
    }

    #[test]
    fn execute_skips_file_when_size_no_longer_matches_preview() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("scan");
        fs::create_dir(&root).unwrap();
        let temp_file = root.join("old.tmp");
        fs::write(&temp_file, b"temp").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        let confirmed = vec![temp_file.to_string_lossy().into_owned()];
        fs::write(&temp_file, b"temp-changed").unwrap();
        let result = execute_cleanup(&db, &db_path, &preview.id, &confirmed, true).unwrap();
        assert_eq!(result.files_deleted, 0);
        assert_eq!(result.files_failed, 1);
        assert!(temp_file.exists());
        assert_eq!(result.failed_paths, confirmed);
    }

    #[test]
    fn rejects_traversal_and_system_preview_roots() {
        let (_dir, db, db_path) = setup();
        assert!(preview_cleanup(&db, &db_path, "/tmp/../etc").is_err());
        assert!(preview_cleanup(&db, &db_path, "/etc").is_err());
        assert!(preview_cleanup(&db, &db_path, "/var").is_err());
    }

    #[test]
    fn parent_symlink_into_protected_location_is_rejected() {
        let fixture = tempfile::tempdir().unwrap();
        let alias = fixture.path().join("alias");
        let protected_root = protected_fixture_root();
        symlink_dir(&protected_root, &alias);
        let db_path = fixture.path().join("appdata").join("ryvexel.sqlite");
        std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let db = Database::open(&db_path).unwrap();
        let db_path = db_path.to_string_lossy().into_owned();
        let protected_child = std::fs::read_dir(&protected_root)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .find(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name())
            .expect("this host has a directory under the protected root");
        let target = alias.join(protected_child);
        assert!(preview_cleanup(&db, &db_path, target.to_str().unwrap()).is_err());
    }

    fn protected_fixture_root() -> std::path::PathBuf {
        #[cfg(unix)]
        {
            std::path::PathBuf::from("/etc")
        }
        #[cfg(windows)]
        {
            std::env::var_os("WINDIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        }
    }

    #[test]
    fn executed_preview_cannot_run_again_and_repeats_count_once() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("scan");
        fs::create_dir(&root).unwrap();
        let file = root.join("a.tmp");
        fs::write(&file, b"temp").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        let path = file.to_string_lossy().into_owned();
        let result = execute_cleanup(&db, &db_path, &preview.id, &[path.clone(), path.clone()], true).unwrap();
        assert_eq!((result.files_deleted, result.files_failed), (1, 0));
        fs::write(&file, b"temp").unwrap();
        let err = execute_cleanup(&db, &db_path, &preview.id, &[path], true).unwrap_err();
        assert_eq!(err.code, "PREVIEW_USED");
        assert!(file.exists());
    }

    #[test]
    fn same_size_rewrite_is_not_deleted() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("scan");
        fs::create_dir(&root).unwrap();
        let file = root.join("a.tmp");
        fs::write(&file, b"temp").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        fs::File::options().write(true).open(&file).unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000)).unwrap();
        let result = execute_cleanup(&db, &db_path, &preview.id, &[file.to_string_lossy().into_owned()], true).unwrap();
        assert_eq!(result.files_failed, 1);
        assert!(file.exists());
    }

    #[test]
    fn a_file_named_cache_is_not_a_cache_folder() {
        assert_eq!(category_index(Path::new("/data/cache")), None);
        assert_eq!(category_index(Path::new("/data/cache/item")), Some(2));
    }

    /// Falls back to a junction, which needs no privilege, when Windows denies symlinks.
    fn symlink_dir(original: &std::path::Path, link: &std::path::Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(original, link).unwrap();
        #[cfg(windows)]
        if let Err(err) = std::os::windows::fs::symlink_dir(original, link) {
            assert_eq!(err.raw_os_error(), Some(1314), "symlink creation failed: {err}");
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(original)
                .output()
                .unwrap();
            assert!(status.status.success(), "junction creation failed");
        }
    }

    #[test]
    fn browser_marker_does_not_match_a_substring() {
        let (dir, db, db_path) = setup();
        let root = dir.path().join("knowledge");
        std::fs::create_dir_all(root.join("cache")).unwrap();
        std::fs::write(root.join("cache").join("item.bin"), b"abcd").unwrap();
        let preview = preview_cleanup(&db, &db_path, root.to_str().unwrap()).unwrap();
        let browser = preview
            .categories
            .iter()
            .find(|category| category.id == "browser_cache")
            .unwrap();
        let application = preview
            .categories
            .iter()
            .find(|category| category.id == "application_cache")
            .unwrap();
        assert_eq!(browser.file_count, 0);
        assert_eq!(application.file_count, 1);
    }
}
