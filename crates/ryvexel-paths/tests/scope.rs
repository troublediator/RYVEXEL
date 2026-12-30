use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use ryvexel_paths::{
    find_duplicates, is_protected_path, path_is_within, reject_symlink_components,
    validate_directory_root, validate_windows_path_syntax, walk_directory,
    walk_directory_controlled, DuplicateCandidate, PendingDirectory, WalkCheckpoint, WalkOptions,
};
use tempfile::tempdir;

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

fn checkpoint() -> WalkCheckpoint {
    WalkCheckpoint {
        stack: Vec::new(),
        visited_dirs: Vec::new(),
        pending_dir: None,
        files_checked: 0,
        files_skipped: 0,
        directories_seen: 1,
    }
}

#[test]
fn windows_syntax_rejects_rewritten_and_redirected_paths() {
    for good in [r"C:\", r"D:\data\file.txt", "c:/data/./file.txt", r"C:\console\com10.txt"] {
        assert!(validate_windows_path_syntax(good).is_ok(), "{good}");
    }
    for bad in [
        r"/\server\share",
        r"\/server\share",
        r"\??\C:\Windows",
        r"\\?\C:\Windows",
        r"C:relative",
        r"\Windows",
        r"C:\data\file.txt:stream",
        r"C:\Windows::$INDEX_ALLOCATION\x",
        r"C:\Windows.\x",
        r"C:\Windows \x",
        r"C:\data\..\Windows",
        r"C:\data\NUL",
        r"C:\data\com1.txt",
        r"C:\data\*.txt",
    ] {
        assert!(validate_windows_path_syntax(bad).is_err(), "{bad}");
    }
}

#[test]
fn directory_root_rejects_namespace_paths() {
    assert!(validate_directory_root("//server/share").is_err());
    assert!(validate_directory_root(r"\\?\C:\").is_err());
    assert!(validate_directory_root(r"/\server\share").is_err());
}

#[test]
fn windows_protection_covers_aliases_and_every_drive() {
    for path in [
        r"C:\.\Windows\win.ini",
        r"c:\WINDOWS\win.ini",
        r"\\?\C:\Windows\win.ini",
        r"C:\Windows.\win.ini",
        r"D:\",
        r"D:\$Recycle.Bin\S-1\x",
        r"E:\System Volume Information\x",
        r"D:\pagefile.sys",
        r"D:\Users\other\Documents\a.txt",
    ] {
        assert!(is_protected_path(Path::new(path), &[]), "{path}");
    }
    assert!(!is_protected_path(Path::new(r"D:\scratch\a.tmp"), &[]));
    assert!(!is_protected_path(Path::new(r"C:\WindowsApps-notes\a.tmp"), &[]));
}

#[test]
fn containment_rejects_parent_segments_and_empty_roots() {
    assert!(!path_is_within(Path::new("/tmp/root/../out"), Path::new("/tmp/root")));
    assert!(!path_is_within(Path::new(r"C:\root\..\out"), Path::new(r"C:\root")));
    assert!(!path_is_within(Path::new("/tmp/root"), Path::new("")));
    assert!(path_is_within(Path::new("/tmp/./root/a"), Path::new("/tmp/root")));
    assert!(is_protected_path(Path::new("/./etc/passwd"), &[]));
}

#[cfg(unix)]
#[test]
fn unix_backslash_is_an_ordinary_character() {
    assert!(!path_is_within(Path::new(r"/tmp/root\x"), Path::new("/tmp/root")));
}

#[test]
fn walk_stays_inside_root_and_skips_links_outside() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("scope");
    let outside = dir.path().join("scope-outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(root.join("in.txt"), b"in").unwrap();
    fs::write(outside.join("out.txt"), b"out").unwrap();
    symlink_dir(&outside, &root.join("escape"));

    let mut seen = Vec::new();
    let summary = walk_directory(
        &text(&root),
        &WalkOptions::default(),
        &AtomicBool::new(false),
        |item| seen.push(item.metadata.path),
        |_| {},
    )
    .unwrap();
    assert_eq!(summary.files_checked, 1);
    assert!(seen.iter().all(|path| Path::new(path).starts_with(&root)));
    assert_eq!(fs::read(outside.join("out.txt")).unwrap(), b"out");
}

#[test]
fn resume_rejects_checkpoint_paths_outside_root() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("scope");
    fs::create_dir(&root).unwrap();
    fs::write(dir.path().join("out.txt"), b"out").unwrap();

    let mut stacked = checkpoint();
    stacked.stack.push((text(dir.path()), 1));
    let mut pending = checkpoint();
    pending.pending_dir = Some(PendingDirectory {
        path: text(&root),
        depth: 0,
        remaining: vec![text(&dir.path().join("out.txt"))],
    });
    for saved in [stacked, pending] {
        let result = walk_directory_controlled(
            &text(&root),
            &WalkOptions::default(),
            &AtomicBool::new(false),
            &AtomicBool::new(false),
            Some(saved),
            |_| panic!("nothing may be visited"),
            |_| {},
        );
        assert!(result.is_err());
    }
}

#[test]
fn resume_does_not_follow_a_directory_replaced_by_a_link() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("scope");
    let outside = dir.path().join("outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir_all(outside.join("deep")).unwrap();
    fs::write(outside.join("out.txt"), b"out").unwrap();
    fs::write(outside.join("deep").join("out2.txt"), b"out").unwrap();
    let swapped = root.join("sub");
    symlink_dir(&outside, &swapped);

    let mut saved = checkpoint();
    saved.stack.push((text(&swapped.join("deep")), 2));
    saved.pending_dir = Some(PendingDirectory {
        path: text(&swapped),
        depth: 1,
        remaining: vec![text(&swapped.join("out.txt"))],
    });
    let summary = walk_directory_controlled(
        &text(&root),
        &WalkOptions::default(),
        &AtomicBool::new(false),
        &AtomicBool::new(false),
        Some(saved),
        |item| assert!(item.skip_reason.is_some()),
        |_| {},
    )
    .unwrap();
    assert_eq!(summary.files_checked, 0);
    assert_eq!(summary.files_skipped, 2);
}

#[cfg(unix)]
#[test]
fn dangling_links_and_non_utf8_names_are_not_followed() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempdir().unwrap();
    let link = dir.path().join("dangling");
    symlink_dir(&dir.path().join("missing"), &link);
    assert!(reject_symlink_components(&link.join("child")).is_err());

    let odd = dir.path().join(std::ffi::OsStr::from_bytes(b"odd\xff"));
    fs::write(&odd, b"x").unwrap();
    let mut reasons = Vec::new();
    let summary = walk_directory(
        &text(dir.path()),
        &WalkOptions::default(),
        &AtomicBool::new(false),
        |item| reasons.extend(item.skip_reason),
        |_| {},
    )
    .unwrap();
    assert_eq!(summary.files_checked, 0);
    assert!(reasons.iter().any(|reason| reason == "unsupported_file_name"));
}

#[test]
fn missing_tail_passes_link_check() {
    let dir = tempdir().unwrap();
    assert!(reject_symlink_components(&dir.path().join("a").join("b")).is_ok());
}

#[test]
fn vanished_or_resized_files_do_not_abort_duplicate_search() {
    let dir = tempdir().unwrap();
    let mut files = Vec::new();
    for (name, body) in [("a", "same"), ("b", "same"), ("c", "same"), ("d", "same")] {
        let path = dir.path().join(name);
        fs::write(&path, body).unwrap();
        files.push(DuplicateCandidate { path: text(&path), size_bytes: 4, identity: None });
    }
    fs::remove_file(dir.path().join("c")).unwrap();
    fs::write(dir.path().join("d"), b"longer").unwrap();
    let groups = find_duplicates(&files, &AtomicBool::new(false)).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].members.len(), 2);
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
fn remote_mounts_are_parsed_from_mountinfo() {
    let info = "1 0 8:1 / / rw - ext4 /dev/sda1 rw\n\
2 1 0:40 / /mnt/my\\040share rw - nfs4 host:/x rw\n\
3 1 0:41 / /mnt/store rw shared:1 - fuse.store store rw\n\
4 1 0:42 / /mnt/ntfs rw - fuseblk /dev/sdb1 rw\n\
5 1 0:43 / / rw - 9p root rw\n";
    assert_eq!(
        ryvexel_paths::remote_mounts(info),
        vec![std::path::PathBuf::from("/mnt/my share"), std::path::PathBuf::from("/mnt/store")]
    );
}

#[cfg(windows)]
#[test]
fn windows_reports_allocated_size() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("big.bin");
    fs::write(&file, vec![1_u8; 64 * 1024]).unwrap();
    let meta = ryvexel_paths::collect_metadata(&file, &fs::symlink_metadata(&file).unwrap());
    assert!(meta.allocated_bytes.is_some_and(|bytes| bytes >= 64 * 1024));
}

#[cfg(windows)]
#[test]
fn substituted_drive_does_not_hide_a_protected_folder() {
    use std::path::PathBuf;
    use std::process::Command;
    let dir = tempdir().unwrap();
    let guarded = dir.path().join("guarded");
    fs::create_dir_all(guarded.join("inner")).unwrap();
    let Some(drive) = ('M'..='Z').rev().map(|c| format!("{c}:")).find(|d| !PathBuf::from(format!("{d}\\")).exists()) else {
        return;
    };
    let mapped = Command::new("subst").arg(&drive).arg(&guarded).output().unwrap();
    assert!(mapped.status.success());
    let roots = vec![guarded.clone()];
    let existing = ryvexel_paths::is_protected_path(&PathBuf::from(format!("{drive}\\inner")), &roots);
    let missing = ryvexel_paths::is_protected_path(&PathBuf::from(format!("{drive}\\new\\a.txt")), &roots);
    let unrelated = ryvexel_paths::is_protected_path(&PathBuf::from(format!("{drive}\\inner")), &[]);
    Command::new("subst").args([drive.as_str(), "/D"]).output().unwrap();
    assert!(existing && missing);
    assert!(!unrelated);
}
