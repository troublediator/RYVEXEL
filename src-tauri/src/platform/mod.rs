use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// Held for the life of the first instance that uses this data directory.
pub struct InstanceLock(#[allow(dead_code)] File);

/// Returns `None` when another instance already owns the data directory.
pub fn acquire_instance_lock(database_path: &Path) -> Option<InstanceLock> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(database_path.with_extension("lock"))
        .ok()?;
    match file.try_lock() {
        Ok(()) => Some(InstanceLock(file)),
        Err(TryLockError::WouldBlock | TryLockError::Error(_)) => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_one_instance_owns_the_data_directory() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("ryvexel.sqlite");
        let first = super::acquire_instance_lock(&db);
        assert!(first.is_some());
        assert!(super::acquire_instance_lock(&db).is_none());
        drop(first);
        assert!(super::acquire_instance_lock(&db).is_some());
    }
}
