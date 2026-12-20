# Quarantine and cleanup preview

This slice copies a selected file into the application data directory, verifies SHA-256, and removes the original only after the copy matches. Cleanup shows a preview of files found in a selected directory. Preview deletes nothing.

## Quarantine

1. The path must be absolute, must not contain `..`, and must not be a UNC or device path.
2. Symbolic links are not followed.
3. Protected locations, the database directory, and the quarantine store are rejected.
4. The file is hashed, copied under the record id, and hashed again.
5. Metadata stores the original path, hash, reason, and time.
6. The original is removed only after the hashes match.
7. If the original cannot be removed, the UI reports that isolation is not complete.
8. Restore rehashes the stored copy. A mismatch sets `integrity_failed` and does not restore.
9. Restore writes only to the stored original path, after that path is checked again.
10. An occupied original path is not overwritten unless overwrite is confirmed.
11. Restore and permanent deletion require confirmation in the UI.
12. Quarantine files are stored without an execute bit on this Linux host and are not launched.

## Cleanup

The user selects a real directory. Preview walks that directory and classifies only files that exist:

- Temporary Files: `.tmp`, `.temp`
- Browser Cache: files under a `cache` folder whose path also names a browser
- Application Cache: files under a `cache` or `caches` folder
- Logs: `.log`
- Old Installers: `.msi`, `.msix`
- Crash Dumps: `.dmp`, `.mdmp`

Recycle Bin and Temporary Update Files stay empty and marked as not deleted by this application. Empty categories stay empty until a scan finds files. No sizes are estimated.

Deletion requires confirmation. Each path must have been in that preview, must still pass the path check, must stay inside the preview root, and must not be a protected location.

## Limits

This pass is verified on Linux with temporary directories. Windows path APIs, recycle-bin emptying, and Windows ACL restriction of the quarantine directory are not verified here.
