# Quarantine and cleanup preview

This slice copies a selected file into the application data directory, verifies SHA-256, and removes the original only after the copy matches. Cleanup shows a preview of files found in a selected directory. Preview deletes nothing.

## Quarantine

1. The path must be absolute, must not contain `..`, and must not be a UNC or device path.
2. Symbolic links and symlink components are not followed.
3. Protected locations, the database directory, and the quarantine store are rejected.
4. Quarantine requires explicit confirmation that the original may be removed after a verified copy exists.
5. The file is hashed, copied under the record id, and hashed again. The source is re-hashed immediately before delete.
6. Metadata stores the original path, hash, reason, and time.
7. The original is removed only after the hashes match and confirmation was given.
8. If the original cannot be removed, the UI reports that isolation is not complete.
9. Integrity check rehashes a stored copy without restoring it. A mismatch sets `integrity_failed`.
10. Restore rehashes the stored copy. A mismatch sets `integrity_failed` and does not restore.
11. Restore writes only to the stored original path, after that path is checked again.
12. An occupied original path is not overwritten unless overwrite is confirmed.
13. Quarantine, restore, and permanent deletion require confirmation in the UI.
14. Quarantine store directories and files use restrictive POSIX permissions on Unix. On Windows, `icacls` removes inherited ACLs and grants Full rights to the current user. This is best-effort ACL hardening, not a sandbox.

## Cleanup

The user selects a real directory. Preview walks that directory and classifies only files that exist:

- Temporary Files: `.tmp`, `.temp`
- Browser Cache: files under a `cache` folder whose path also names a browser
- Application Cache: files under a `cache` or `caches` folder
- Logs: `.log`
- Old Installers: `.msi`, `.msix`
- Crash Dumps: `.dmp`, `.mdmp`

Recycle Bin and Temporary Update Files stay empty and marked as not deleted by this application. Empty categories stay empty until a scan finds files. No sizes are estimated.

Deletion requires confirmation. Each path must have been in that preview, must still pass the path check, must stay inside the preview root, must not be protected, and must still match its preview size.

## Protected locations

Linux protected roots include system prefixes such as `/usr`, `/etc`, `/var`, and `/opt`. Windows protected roots include `Windows`, `System32`, `SysWOW64`, `Program Files`, `Program Files (x86)`, `WindowsApps`, `ProgramData`, and common user folders when `USERPROFILE` is set. Cleanup and quarantine refuse those locations.

## Execution safeguards

- A cleanup preview can be executed once. Files whose size or modification time changed are kept.
- On Windows the real location behind short names and `subst` drives is checked against protected locations.
- Restore verifies the copied bytes before replacing an existing file and checks every ancestor for links.

## Limits

This pass is covered by Linux and Windows CI tests where configured, but a CI pass is not a manual Windows desktop verification. Windows junctions and other NTFS reparse points are not specially classified here. Symlink skips apply when the host reports a symlink; this does not prove junction-safe behavior on Windows. Recycle-bin emptying remains out of scope.
