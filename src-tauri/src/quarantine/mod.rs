use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use ryvexel_db::{Database, QuarantineInsert, QuarantineItemRecord};
use ryvexel_paths::{
    is_protected_path, reject_symlink_components, sha256_file, validate_absolute_path,
    validate_existing_file,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::error::AppError;

const MAX_REASON: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineMetadata {
    pub original_removed: bool,
    pub isolation_complete: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineItemView {
    pub id: String,
    pub original_path: String,
    pub stored_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub reason: String,
    pub quarantined_at: String,
    pub restored_at: Option<String>,
    pub deleted_at: Option<String>,
    pub status: String,
    pub original_removed: bool,
    pub isolation_complete: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineList {
    pub items: Vec<QuarantineItemView>,
    pub store_path: String,
    pub notes: Vec<String>,
}

pub fn store_dir(database_path: &str) -> PathBuf {
    Path::new(database_path)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("quarantine")
}

pub fn quarantine_file(
    db: &Database,
    database_path: &str,
    original_path: &str,
    reason: &str,
    detection_id: Option<&str>,
    confirmed: bool,
) -> Result<QuarantineItemView, AppError> {
    if !confirmed {
        return Err(AppError::new(
            "CONFIRMATION_REQUIRED",
            "Quarantine requires confirmation that the original file may be removed after a verified copy exists.",
            None,
        ));
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(AppError::invalid_argument(
            "A quarantine reason is required.",
        ));
    }
    if reason.len() > MAX_REASON || reason.chars().any(|ch| ch.is_control()) {
        return Err(AppError::invalid_argument(
            "The quarantine reason is not valid.",
        ));
    }

    let source = validate_existing_file(original_path).map_err(path_error)?;
    let store = store_dir(database_path);
    let extra = protected_extra(database_path, &store);
    if is_protected_path(&source, &extra) {
        return Err(AppError::new(
            "PROTECTED_PATH",
            "This path is in a protected location and is not quarantined.",
            Some(source.display().to_string()),
        ));
    }

    fs::create_dir_all(&store).map_err(io_error)?;
    restrict_dir(&store)?;

    let cancel = AtomicBool::new(false);
    let original_hash = sha256_file(&source, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    let size = fs::metadata(&source).map_err(io_error)?.len() as i64;

    let id = Uuid::new_v4().to_string();
    let stored = store.join(&id);
    fs::copy(&source, &stored).map_err(io_error)?;
    if let Err(err) = restrict_file(&stored) {
        let _ = fs::remove_file(&stored);
        return Err(err);
    }

    let copy_hash = sha256_file(&stored, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    if copy_hash != original_hash {
        let _ = fs::remove_file(&stored);
        return Err(AppError::new(
            "HASH_MISMATCH",
            "The quarantine copy did not match the original hash. The original file was left in place.",
            None,
        ));
    }

    // Re-hash the source immediately before delete so a concurrent rewrite cannot
    // leave a mismatched original removed after a matching copy was stored.
    let source_again = sha256_file(&source, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    if source_again != copy_hash {
        let _ = fs::remove_file(&stored);
        return Err(AppError::new(
            "HASH_MISMATCH",
            "The original file changed after the quarantine copy was made. The original was left in place.",
            None,
        ));
    }

    let metadata = json!({
        "originalRemoved": false,
        "isolationComplete": false,
    });
    if let Err(err) = db.insert_quarantine_item(&QuarantineInsert {
        id: id.clone(),
        original_path: source.to_string_lossy().into_owned(),
        stored_path: stored.to_string_lossy().into_owned(),
        sha256: original_hash,
        size_bytes: size,
        reason: reason.to_string(),
        detection_id: detection_id.map(str::to_string),
        metadata_json: metadata.to_string(),
    }) {
        let _ = fs::remove_file(&stored);
        return Err(err.into());
    }

    let original_removed = match fs::remove_file(&source) {
        Ok(()) => true,
        Err(_) => false,
    };
    let isolation_complete = original_removed;
    let updated = json!({
        "originalRemoved": original_removed,
        "isolationComplete": isolation_complete,
    });
    db.update_quarantine_status(&id, "quarantined", false, false, Some(&updated.to_string()))?;

    load_view(db, &id)
}

pub fn verify_item_integrity(
    db: &Database,
    database_path: &str,
    id: &str,
) -> Result<QuarantineItemView, AppError> {
    let item = db
        .get_quarantine_item(id)?
        .ok_or_else(|| AppError::invalid_argument("Quarantine item was not found."))?;
    if item.status != "quarantined" && item.status != "integrity_failed" {
        return Err(AppError::invalid_argument(
            "Only a stored quarantine copy can be integrity-checked.",
        ));
    }
    let store = store_dir(database_path);
    let stored = validate_store_object(&item.stored_path, &store)?;
    let cancel = AtomicBool::new(false);
    let current_hash = sha256_file(&stored, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    if current_hash != item.sha256 {
        db.update_quarantine_status(id, "integrity_failed", false, false, None)?;
        return Err(AppError::new(
            "INTEGRITY_FAILED",
            "The quarantined copy no longer matches the stored hash.",
            None,
        ));
    }
    if item.status == "integrity_failed" {
        db.update_quarantine_status(id, "quarantined", false, false, None)?;
    }
    load_view(db, id)
}

pub fn list_items(db: &Database, database_path: &str) -> Result<QuarantineList, AppError> {
    let store = store_dir(database_path);
    let items = db
        .list_quarantine_items()?
        .into_iter()
        .map(view_from_record)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(QuarantineList {
        items,
        store_path: store.to_string_lossy().into_owned(),
        notes: vec![
            "A file is copied and hashed before the original is removed.".into(),
            "If the original could not be removed, isolation is not complete.".into(),
            "Quarantine, restore, and permanent delete require confirmation. Quarantine files are not executed.".into(),
            "Use integrity check to re-verify a stored copy without restoring it.".into(),
        ],
    })
}

pub fn restore_item(
    db: &Database,
    database_path: &str,
    id: &str,
    confirmed: bool,
    overwrite: bool,
) -> Result<QuarantineItemView, AppError> {
    if !confirmed {
        return Err(AppError::new(
            "CONFIRMATION_REQUIRED",
            "Restore requires confirmation.",
            None,
        ));
    }
    let item = db
        .get_quarantine_item(id)?
        .ok_or_else(|| AppError::invalid_argument("Quarantine item was not found."))?;
    if item.status != "quarantined" {
        return Err(AppError::invalid_argument(
            "Only a quarantined item can be restored.",
        ));
    }

    let store = store_dir(database_path);
    let stored = validate_store_object(&item.stored_path, &store)?;
    let cancel = AtomicBool::new(false);
    let current_hash = sha256_file(&stored, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    if current_hash != item.sha256 {
        db.update_quarantine_status(id, "integrity_failed", false, false, None)?;
        return Err(AppError::new(
            "INTEGRITY_FAILED",
            "The quarantined copy no longer matches the stored hash. Restore was not performed.",
            None,
        ));
    }

    let original = validate_restore_path(&item.original_path)?;
    let extra = protected_extra(database_path, &store);
    if is_protected_path(&original, &extra) {
        return Err(AppError::new(
            "PROTECTED_PATH",
            "The original path is protected, so the file was not restored there.",
            Some(original.display().to_string()),
        ));
    }
    if original.exists() {
        let metadata = fs::symlink_metadata(&original).map_err(io_error)?;
        if metadata.file_type().is_symlink() {
            return Err(AppError::invalid_argument(
                "The original path is a symbolic link. Restore was not performed.",
            ));
        }
        if !overwrite {
            return Err(AppError::new(
                "PATH_OCCUPIED",
                "The original path is occupied. Confirm overwrite to replace it.",
                Some(original.display().to_string()),
            ));
        }
        if !metadata.is_file() {
            return Err(AppError::invalid_argument(
                "The original path is occupied by a non-file object.",
            ));
        }
    }

    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
        reject_symlink_components(parent).map_err(path_error)?;
    }
    fs::copy(&stored, &original).map_err(io_error)?;
    let restored_hash = sha256_file(&original, &cancel)
        .map_err(path_error)?
        .ok_or_else(|| AppError::new("INTERNAL", "Hashing was cancelled.", None))?;
    if restored_hash != item.sha256 {
        let _ = fs::remove_file(&original);
        return Err(AppError::new(
            "HASH_MISMATCH",
            "The restored file did not match the stored hash. The copy remains in quarantine.",
            None,
        ));
    }
    fs::remove_file(&stored).map_err(io_error)?;
    db.update_quarantine_status(id, "restored", true, false, None)?;
    load_view(db, id)
}

pub fn delete_item(
    db: &Database,
    database_path: &str,
    id: &str,
    confirmed: bool,
) -> Result<QuarantineItemView, AppError> {
    if !confirmed {
        return Err(AppError::new(
            "CONFIRMATION_REQUIRED",
            "Permanent deletion requires confirmation.",
            None,
        ));
    }
    let item = db
        .get_quarantine_item(id)?
        .ok_or_else(|| AppError::invalid_argument("Quarantine item was not found."))?;
    if item.status != "quarantined" && item.status != "integrity_failed" {
        return Err(AppError::invalid_argument(
            "Only a stored quarantine item can be deleted.",
        ));
    }
    let store = store_dir(database_path);
    let stored = PathBuf::from(&item.stored_path);
    if stored.exists() {
        let checked = validate_store_object(&item.stored_path, &store)?;
        fs::remove_file(&checked).map_err(io_error)?;
    }
    db.update_quarantine_status(id, "deleted", false, true, None)?;
    load_view(db, id)
}

fn validate_restore_path(input: &str) -> Result<PathBuf, AppError> {
    let path = validate_absolute_path(input).map_err(path_error)?;
    if path.exists() {
        reject_symlink_components(&path).map_err(path_error)?;
    } else if let Some(parent) = path.parent() {
        if parent.exists() {
            reject_symlink_components(parent).map_err(path_error)?;
        }
    }
    Ok(path)
}

fn validate_store_object(stored_path: &str, store: &Path) -> Result<PathBuf, AppError> {
    let stored = validate_existing_file(stored_path).map_err(path_error)?;
    if stored.parent() != Some(store) {
        return Err(AppError::new(
            "UNSAFE_PATH",
            "The stored object is outside the quarantine store.",
            Some(stored.display().to_string()),
        ));
    }
    Ok(stored)
}

fn load_view(db: &Database, id: &str) -> Result<QuarantineItemView, AppError> {
    db.get_quarantine_item(id)?
        .ok_or_else(|| AppError::new("INTERNAL", "Quarantine item was not stored.", None))
        .and_then(view_from_record)
}

fn view_from_record(record: QuarantineItemRecord) -> Result<QuarantineItemView, AppError> {
    let metadata: QuarantineMetadata =
        serde_json::from_str(&record.metadata_json).unwrap_or(QuarantineMetadata {
            original_removed: record.status == "quarantined",
            isolation_complete: record.status == "quarantined",
        });
    Ok(QuarantineItemView {
        id: record.id,
        original_path: record.original_path,
        stored_path: record.stored_path,
        sha256: record.sha256,
        size_bytes: record.size_bytes,
        reason: record.reason,
        quarantined_at: record.quarantined_at,
        restored_at: record.restored_at,
        deleted_at: record.deleted_at,
        status: record.status,
        original_removed: metadata.original_removed,
        isolation_complete: metadata.isolation_complete,
    })
}

fn protected_extra(database_path: &str, store: &Path) -> Vec<PathBuf> {
    let mut extra = vec![store.to_path_buf()];
    if let Some(parent) = Path::new(database_path).parent() {
        extra.push(parent.to_path_buf());
    }
    extra
}

fn restrict_dir(path: &Path) -> Result<(), AppError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(io_error)?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        return restrict_with_icacls(path, true);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Ok(())
    }
}

fn restrict_file(path: &Path) -> Result<(), AppError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(io_error)?;
        return Ok(());
    }
    #[cfg(windows)]
    {
        return restrict_with_icacls(path, false);
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Ok(())
    }
}

/// Lock the quarantine store object to the current user via `icacls`.
/// Inheritance is removed so other accounts do not retain inherited rights.
/// This is best-effort host ACL hardening; it is not a full sandbox.
#[cfg(windows)]
fn restrict_with_icacls(path: &Path, directory: bool) -> Result<(), AppError> {
    use std::process::Command;

    let user = std::env::var("USERNAME").map_err(|_| {
        AppError::new(
            "INTERNAL",
            "USERNAME is required to restrict the quarantine store on Windows.",
            None,
        )
    })?;
    if user.is_empty() || user.contains(|ch: char| ch == '"' || ch.is_control()) {
        return Err(AppError::new(
            "INTERNAL",
            "USERNAME is not valid for quarantine ACL restriction.",
            None,
        ));
    }
    let path_str = path.to_string_lossy();
    let inherit = Command::new("icacls")
        .args([path_str.as_ref(), "/inheritance:r"])
        .output()
        .map_err(io_error)?;
    if !inherit.status.success() {
        return Err(AppError::new(
            "PATH_IO_ERROR",
            "Could not clear inherited ACLs on the quarantine store object.",
            Some(String::from_utf8_lossy(&inherit.stderr).into_owned()),
        ));
    }
    let grant = if directory {
        format!("{user}:(OI)(CI)F")
    } else {
        format!("{user}:F")
    };
    let granted = Command::new("icacls")
        .args([path_str.as_ref(), "/grant:r", &grant])
        .output()
        .map_err(io_error)?;
    if !granted.status.success() {
        return Err(AppError::new(
            "PATH_IO_ERROR",
            "Could not grant the current user Full ACL rights on the quarantine store object.",
            Some(String::from_utf8_lossy(&granted.stderr).into_owned()),
        ));
    }
    Ok(())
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
        let db_dir = dir.path().join("appdata");
        fs::create_dir(&db_dir).unwrap();
        let db_path = db_dir.join("ryvexel.sqlite");
        let db = Database::open(&db_path).unwrap();
        (dir, db, db_path.to_string_lossy().into_owned())
    }

    #[test]
    fn quarantine_copies_hashes_and_removes_the_original() {
        let (dir, db, db_path) = setup();
        let source = dir.path().join("sample.bin");
        fs::write(&source, b"synthetic-bytes").unwrap();
        assert!(
            quarantine_file(
                &db,
                &db_path,
                source.to_str().unwrap(),
                "synthetic test file",
                None,
                false,
            )
            .is_err()
        );
        assert!(source.exists());
        let item = quarantine_file(
            &db,
            &db_path,
            source.to_str().unwrap(),
            "synthetic test file",
            None,
            true,
        )
        .unwrap();
        assert!(!source.exists());
        assert!(Path::new(&item.stored_path).exists());
        assert_eq!(item.status, "quarantined");
        assert!(item.isolation_complete);
        assert_eq!(item.reason, "synthetic test file");
        assert!(!item.sha256.is_empty());
        assert!(!item.quarantined_at.is_empty());
        assert_eq!(
            Path::new(&item.stored_path)
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            item.id
        );
        let verified = verify_item_integrity(&db, &db_path, &item.id).unwrap();
        assert_eq!(verified.status, "quarantined");
    }

    #[test]
    fn restore_requires_confirmation_and_matching_hash() {
        let (dir, db, db_path) = setup();
        let source = dir.path().join("restore-me.txt");
        fs::write(&source, b"restore-bytes").unwrap();
        let item = quarantine_file(
            &db,
            &db_path,
            source.to_str().unwrap(),
            "restore test",
            None,
            true,
        )
        .unwrap();
        assert!(restore_item(&db, &db_path, &item.id, false, false).is_err());
        let restored = restore_item(&db, &db_path, &item.id, true, false).unwrap();
        assert_eq!(restored.status, "restored");
        assert_eq!(fs::read(&source).unwrap(), b"restore-bytes");
    }

    #[test]
    fn tampered_copy_sets_integrity_failed_and_does_not_restore() {
        let (dir, db, db_path) = setup();
        let source = dir.path().join("tamper.txt");
        fs::write(&source, b"original").unwrap();
        let item = quarantine_file(
            &db,
            &db_path,
            source.to_str().unwrap(),
            "tamper test",
            None,
            true,
        )
        .unwrap();
        fs::write(&item.stored_path, b"changed").unwrap();
        let verify_err = verify_item_integrity(&db, &db_path, &item.id).unwrap_err();
        assert_eq!(verify_err.code, "INTEGRITY_FAILED");
        let stored = db.get_quarantine_item(&item.id).unwrap().unwrap();
        assert_eq!(stored.status, "integrity_failed");
        assert!(!source.exists());

        let source2 = dir.path().join("tamper-restore.txt");
        fs::write(&source2, b"original2").unwrap();
        let item2 = quarantine_file(
            &db,
            &db_path,
            source2.to_str().unwrap(),
            "tamper restore test",
            None,
            true,
        )
        .unwrap();
        fs::write(&item2.stored_path, b"changed2").unwrap();
        let err = restore_item(&db, &db_path, &item2.id, true, false).unwrap_err();
        assert_eq!(err.code, "INTEGRITY_FAILED");
        assert!(!source2.exists());
    }

    #[test]
    fn delete_requires_confirmation() {
        let (dir, db, db_path) = setup();
        let source = dir.path().join("delete-me.txt");
        fs::write(&source, b"delete").unwrap();
        let item = quarantine_file(
            &db,
            &db_path,
            source.to_str().unwrap(),
            "delete test",
            None,
            true,
        )
        .unwrap();
        assert!(delete_item(&db, &db_path, &item.id, false).is_err());
        let deleted = delete_item(&db, &db_path, &item.id, true).unwrap();
        assert_eq!(deleted.status, "deleted");
        assert!(!Path::new(&item.stored_path).exists());
    }

    #[test]
    fn rejects_traversal_and_system_paths() {
        let (_dir, db, db_path) = setup();
        assert!(
            quarantine_file(&db, &db_path, "/tmp/../etc/passwd", "no", None, true).is_err()
        );
        assert!(quarantine_file(&db, &db_path, "/etc/passwd", "no", None, true).is_err());
    }

    #[test]
    fn occupied_original_is_not_overwritten_without_confirmation() {
        let (dir, db, db_path) = setup();
        let source = dir.path().join("occupied.txt");
        fs::write(&source, b"first").unwrap();
        let item = quarantine_file(
            &db,
            &db_path,
            source.to_str().unwrap(),
            "occupy test",
            None,
            true,
        )
        .unwrap();
        fs::write(&source, b"blocker").unwrap();
        let err = restore_item(&db, &db_path, &item.id, true, false).unwrap_err();
        assert_eq!(err.code, "PATH_OCCUPIED");
        assert_eq!(fs::read(&source).unwrap(), b"blocker");
    }
}
