use std::fs::{self, File};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use ryvexel_paths::{
    find_duplicates, sha256_file, validate_directory_root, walk_directory,
    walk_directory_controlled, DuplicateCandidate, WalkOptions,
};
use tempfile::tempdir;

fn write_file(path: &std::path::Path, bytes: &[u8]) {
    let mut file = File::create(path).unwrap();
    file.write_all(bytes).unwrap();
}

#[test]
fn rejects_relative_and_parent_paths() {
    assert!(validate_directory_root("relative").is_err());
    assert!(validate_directory_root("/tmp/../etc").is_err());
}

#[test]
fn walk_records_real_sizes_and_separate_timestamps() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("nested")).unwrap();
    write_file(&root.join("a.txt"), b"hello");
    write_file(&root.join("nested").join("b.txt"), b"world!!");

    let cancel = AtomicBool::new(false);
    let items = Mutex::new(Vec::new());
    let summary = walk_directory(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        |item| items.lock().unwrap().push(item),
        |_| {},
    )
    .unwrap();

    assert!(!summary.cancelled);
    assert_eq!(summary.files_checked, 2);
    let items = items.into_inner().unwrap();
    let files: Vec<_> = items
        .iter()
        .filter(|item| item.skip_reason.is_none())
        .collect();
    let total: u64 = files.iter().map(|item| item.metadata.size_bytes).sum();
    assert_eq!(total, 5 + 7);
    for item in files {
        assert!(item.metadata.modified_at_fs.is_some());
        assert!(item.metadata.accessed_at_fs.is_some());
        // Created time is optional on Linux and must stay a separate field.
        let _ = &item.metadata.created_at_fs;
        if let Some(allocated) = item.metadata.allocated_bytes {
            assert!(allocated >= item.metadata.size_bytes || allocated > 0);
        }
    }
}

#[test]
fn symlink_is_skipped_and_does_not_loop() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("real")).unwrap();
    write_file(&root.join("real").join("keep.txt"), b"keep");
    symlink_dir(root, &root.join("loop"));
    symlink_file(&root.join("real").join("keep.txt"), &root.join("file-link"));

    let cancel = AtomicBool::new(false);
    let skipped = Mutex::new(Vec::new());
    let summary = walk_directory(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        |item| {
            if item.skip_reason.is_some() {
                skipped.lock().unwrap().push(item);
            }
        },
        |_| {},
    )
    .unwrap();

    assert_eq!(summary.files_checked, 1);
    assert!(summary.files_skipped >= 2);
    let skipped = skipped.into_inner().unwrap();
    assert!(skipped
        .iter()
        .all(|item| item.skip_reason.as_deref() == Some("symlink_not_followed")));
}

#[cfg(unix)]
#[test]
fn inaccessible_directory_increments_skip_count() {
    use std::os::unix::fs::PermissionsExt;

    if libc_geteuid() == 0 {
        return;
    }
    let dir = tempdir().unwrap();
    let root = dir.path();
    let locked = root.join("locked");
    fs::create_dir(&locked).unwrap();
    write_file(&locked.join("secret.txt"), b"nope");
    write_file(&root.join("visible.txt"), b"yes");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let cancel = AtomicBool::new(false);
    let summary = walk_directory(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        |_| {},
        |_| {},
    )
    .unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(summary.files_checked, 1);
    assert!(summary.files_skipped >= 1);
}

#[cfg(unix)]
#[test]
fn profile_walk_skips_proc_when_pseudo_filesystems_are_excluded() {
    let cancel = AtomicBool::new(false);
    let pause = AtomicBool::new(false);
    let mut reasons = Vec::new();
    let summary = walk_directory_controlled(
        "/proc",
        &WalkOptions {
            progress_interval: Duration::from_millis(1),
            max_depth: None,
            skip_pseudo_filesystems: true,
        },
        &cancel,
        &pause,
        None,
        |item| {
            if let Some(reason) = item.skip_reason {
                reasons.push(reason);
            }
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(summary.files_checked, 0);
    assert!(summary.files_skipped >= 1);
    assert!(reasons.iter().any(|reason| reason == "pseudo_filesystem"));
}

#[test]
fn pause_checkpoint_resumes_without_repeating_or_skipping_files() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();
    fs::create_dir(root.join("nested")).unwrap();
    for index in 0..12 {
        write_file(&root.join(format!("f{index}.txt")), b"payload");
        write_file(&root.join("nested").join(format!("n{index}.txt")), b"nested");
    }

    let cancel = AtomicBool::new(false);
    let pause = AtomicBool::new(false);
    let mut first_paths = Vec::new();
    let paused = walk_directory_controlled(
        root.to_str().unwrap(),
        &WalkOptions {
            progress_interval: Duration::from_millis(1),
            max_depth: None,
            skip_pseudo_filesystems: false,
        },
        &cancel,
        &pause,
        None,
        |item| {
            if item.skip_reason.is_none() {
                first_paths.push(item.metadata.path.clone());
            }
            if first_paths.len() == 5 {
                pause.store(true, Ordering::Relaxed);
            }
        },
        |_| {},
    )
    .unwrap();
    assert!(paused.paused);
    assert!(!paused.cancelled);
    let checkpoint = paused.checkpoint.expect("checkpoint");
    assert!(paused.files_checked < 24);

    pause.store(false, Ordering::Relaxed);
    let mut resumed_paths = Vec::new();
    let finished = walk_directory_controlled(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        &pause,
        Some(checkpoint),
        |item| {
            if item.skip_reason.is_none() {
                resumed_paths.push(item.metadata.path.clone());
            }
        },
        |_| {},
    )
    .unwrap();
    assert!(!finished.paused);
    assert!(!finished.cancelled);
    assert_eq!(finished.files_checked, 24);

    let mut combined = first_paths;
    combined.extend(resumed_paths);
    combined.sort();
    combined.dedup();
    assert_eq!(combined.len(), 24);
}

#[test]
fn walk_survives_files_removed_during_scan() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let late = root.join("zzz");
    fs::create_dir(&late).unwrap();
    let keep = late.join("keep.txt");
    let victim = late.join("victim.txt");
    write_file(&keep, b"keep");
    write_file(&victim, b"remove-me");
    let cancel = AtomicBool::new(false);
    let removed = AtomicBool::new(false);
    let skip_reasons = Mutex::new(Vec::new());
    let summary = walk_directory(
        root.to_str().unwrap(),
        &WalkOptions {
            progress_interval: Duration::from_millis(1),
            max_depth: None,
            skip_pseudo_filesystems: false,
        },
        &cancel,
        |item| {
            if item.skip_reason.is_none()
                && item.metadata.path.contains("zzz")
                && !removed.swap(true, Ordering::Relaxed)
            {
                let other = if item.metadata.path.ends_with("keep.txt") {
                    &victim
                } else {
                    &keep
                };
                let _ = fs::remove_file(other);
            }
            if let Some(reason) = item.skip_reason.clone() {
                skip_reasons.lock().unwrap().push(reason);
            }
        },
        |_| {},
    )
    .unwrap();
    assert!(!summary.cancelled);
    assert_eq!(summary.files_checked, 1);
    assert!(summary.files_skipped >= 1);
    let reasons = skip_reasons.into_inner().unwrap();
    assert!(
        reasons.iter().any(|reason| reason.starts_with("access_error")),
        "expected an access_error skip after mid-walk sibling delete, got {reasons:?}"
    );
}

#[test]
fn cancel_stops_the_walk() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_path_buf();
    for index in 0..40 {
        write_file(&root.join(format!("f{index}.txt")), b"payload");
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::clone(&cancel);
    let handle = thread::spawn(move || {
        walk_directory(
            root.to_str().unwrap(),
            &WalkOptions {
                progress_interval: Duration::from_millis(1),
                max_depth: None,
                skip_pseudo_filesystems: false,
            },
            &cancel_flag,
            |_| thread::sleep(Duration::from_millis(5)),
            |_| {},
        )
        .unwrap()
    });
    thread::sleep(Duration::from_millis(20));
    cancel.store(true, Ordering::Relaxed);
    let summary = handle.join().unwrap();
    assert!(summary.cancelled);
    assert!(summary.files_checked < 40);
}

#[test]
fn duplicates_use_size_then_hash_and_ignore_hardlink_waste() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let original = root.join("one.bin");
    let copy = root.join("two.bin");
    let link = root.join("one-link.bin");
    write_file(&original, b"duplicate-bytes");
    write_file(&copy, b"duplicate-bytes");
    fs::hard_link(&original, &link).unwrap();
    write_file(&root.join("unique.bin"), b"other");

    let cancel = AtomicBool::new(false);
    let mut files = Vec::new();
    walk_directory(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        |item| {
            if item.skip_reason.is_none() {
                files.push(DuplicateCandidate {
                    path: item.metadata.path,
                    size_bytes: item.metadata.size_bytes,
                    identity: item.metadata.identity,
                });
            }
        },
        |_| {},
    )
    .unwrap();

    let groups = find_duplicates(&files, &cancel).unwrap();
    assert_eq!(groups.len(), 1);
    let group = &groups[0];
    assert_eq!(group.size_bytes, 15);
    assert_eq!(group.members.len(), 3);
    assert!(!group.hardlink_only);
    assert_eq!(group.wasted_bytes, 15);
}

#[test]
fn hardlink_only_group_reports_zero_waste() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let original = root.join("one.bin");
    write_file(&original, b"same-inode");
    fs::hard_link(&original, root.join("two.bin")).unwrap();

    let cancel = AtomicBool::new(false);
    let mut files = Vec::new();
    walk_directory(
        root.to_str().unwrap(),
        &WalkOptions::default(),
        &cancel,
        |item| {
            if item.skip_reason.is_none() {
                files.push(DuplicateCandidate {
                    path: item.metadata.path,
                    size_bytes: item.metadata.size_bytes,
                    identity: item.metadata.identity,
                });
            }
        },
        |_| {},
    )
    .unwrap();
    let groups = find_duplicates(&files, &cancel).unwrap();
    assert_eq!(groups.len(), 1);
    assert!(groups[0].hardlink_only);
    assert_eq!(groups[0].wasted_bytes, 0);
}

#[test]
fn sha256_matches_known_digest() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("hash.txt");
    write_file(&path, b"abc");
    let cancel = AtomicBool::new(false);
    let digest = sha256_file(&path, &cancel).unwrap().unwrap();
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

fn symlink_dir(original: &std::path::Path, link: &std::path::Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(original, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(original, link).unwrap();
}

fn symlink_file(original: &std::path::Path, link: &std::path::Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(original, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(original, link).unwrap();
}

#[cfg(unix)]
fn libc_geteuid() -> u32 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                line.strip_prefix("Uid:")
                    .and_then(|rest| rest.split_whitespace().next())
                    .and_then(|value| value.parse().ok())
            })
        })
        .unwrap_or(1)
}
