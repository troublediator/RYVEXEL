use std::fs;
use std::path::Path;

use ryvexel_paths::{
    is_protected_path, path_is_within, validate_absolute_path, validate_existing_file,
};
use tempfile::tempdir;

#[test]
fn rejects_traversal_relative_and_unc_paths() {
    assert!(validate_absolute_path("relative.txt").is_err());
    assert!(validate_absolute_path("/tmp/../etc/passwd").is_err());
    assert!(validate_absolute_path("//server/share/file.txt").is_err());
    assert!(validate_absolute_path("").is_err());
}

#[test]
fn accepts_a_real_temp_file_and_rejects_a_symlink() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("sample.txt");
    fs::write(&file, b"abc").unwrap();
    assert!(validate_existing_file(file.to_str().unwrap()).is_ok());

    let link = dir.path().join("link.txt");
    if !symlink_file(&file, &link) {
        return;
    }
    assert!(validate_existing_file(link.to_str().unwrap()).is_err());
}

/// Returns false only when Windows denies symlink creation (error 1314).
fn symlink_file(original: &std::path::Path, link: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(original, link).unwrap();
        true
    }
    #[cfg(windows)]
    {
        match std::os::windows::fs::symlink_file(original, link) {
            Ok(()) => true,
            Err(err) if err.raw_os_error() == Some(1314) => {
                eprintln!("skipped: this account cannot create file symlinks");
                false
            }
            Err(err) => panic!("symlink creation failed: {err}"),
        }
    }
}

#[test]
fn protected_system_locations_are_recognized() {
    assert!(is_protected_path(Path::new("/"), &[]));
    assert!(is_protected_path(Path::new("/etc/passwd"), &[]));
    assert!(is_protected_path(Path::new("/usr/bin/true"), &[]));
    assert!(is_protected_path(Path::new("/var/log/syslog"), &[]));
    assert!(is_protected_path(Path::new("/opt/vendor"), &[]));
    assert!(is_protected_path(Path::new("/run/lock"), &[]));
    let dir = tempdir().unwrap();
    assert!(!is_protected_path(&dir.path().join("cache.tmp"), &[]));
    assert!(path_is_within(
        &dir.path().join("nested/file.txt"),
        dir.path()
    ));
    assert!(!path_is_within(Path::new("/tmp/other"), dir.path()));
    assert!(path_is_within(Path::new("/tmp/file"), Path::new("/")));
}

#[test]
fn windows_protected_locations_match_by_normalized_path() {
    assert!(is_protected_path(Path::new("C:\\Windows\\System32\\cmd.exe"), &[]));
    assert!(is_protected_path(Path::new("C:\\Program Files\\WindowsApps\\x"), &[]));
    assert!(is_protected_path(Path::new("C:\\ProgramData\\Package Cache\\x"), &[]));
    assert!(!is_protected_path(Path::new("C:\\Users\\someone\\AppData\\Local\\Temp\\a.tmp"), &[]));
}


#[test]
fn rejects_windows_device_extended_and_oversized_paths() {
    assert!(validate_absolute_path("C:\\\\?\\C:\\Windows\\System32\\cmd.exe").is_err());
    assert!(validate_absolute_path("\\\\?\\C:\\Windows\\System32\\cmd.exe").is_err());
    assert!(validate_absolute_path("\\\\.\\PhysicalDrive0").is_err());
    assert!(validate_absolute_path(&format!("/{}/", "a".repeat(4096))).is_err());
    assert!(validate_absolute_path("/tmp/\u{0007}evil").is_err());
}



#[cfg(not(windows))]
#[test]
fn path_containment_respects_case_sensitive_filesystems() {
    use ryvexel_paths::path_is_within;
    use std::path::Path;

    assert!(!path_is_within(
        Path::new("/tmp/case-sensitive/file.txt"),
        Path::new("/tmp/Case-Sensitive"),
    ));
    assert!(path_is_within(
        Path::new("/tmp/Case-Sensitive/file.txt"),
        Path::new("/tmp/Case-Sensitive"),
    ));
}


