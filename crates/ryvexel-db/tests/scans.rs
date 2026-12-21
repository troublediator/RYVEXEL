use ryvexel_db::{Database, DetectedFileInsert, FileMetadataInsert};

#[test]
fn scan_session_persists_files_and_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ryvexel.sqlite");
    let session_id;
    {
        let db = Database::open(&path).unwrap();
        session_id = db
            .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
            .unwrap();
        db.insert_walk_batch(
            &session_id,
            &[DetectedFileInsert {
                path: "/tmp/example/a.txt".into(),
                size_bytes: 5,
                allocated_bytes: Some(4096),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            }],
            &[FileMetadataInsert {
                path: "/tmp/example/a.txt".into(),
                name: "a.txt".into(),
                extension: Some("txt".into()),
                size_bytes: 5,
                allocated_bytes: Some(4096),
                created_at_fs: None,
                modified_at_fs: Some("2026-12-21T00:00:00Z".into()),
                accessed_at_fs: Some("2026-12-21T00:01:00Z".into()),
                sha256: None,
                volume_serial: Some("1".into()),
                file_index: Some("2".into()),
                hardlink_count: Some(1),
                file_type: "file".into(),
                analysis_status: "metadata".into(),
            }],
        )
        .unwrap();
        db.finish_scan_session(
            &session_id,
            "completed",
            "2026-12-21T00:02:00Z",
            1,
            0,
            None,
            None,
        )
        .unwrap();
    }

    let db = Database::open(&path).unwrap();
    let session = db.get_scan_session(&session_id).unwrap().unwrap();
    assert_eq!(session.status, "completed");
    assert_eq!(session.files_checked, 1);
    let files = db.list_detected_files(&session_id, 10, 0).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].size_bytes, 5);
    assert_eq!(files[0].created_at_fs, None);
    assert_eq!(
        files[0].modified_at_fs.as_deref(),
        Some("2026-12-21T00:00:00Z")
    );
    assert_eq!(
        files[0].accessed_at_fs.as_deref(),
        Some("2026-12-21T00:01:00Z")
    );
}

#[test]
fn disk_totals_group_checked_files_by_folder_and_extension() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(dir.path().join("ryvexel.sqlite")).unwrap();
    let session_id = db
        .create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z")
        .unwrap();
    db.insert_walk_batch(
        &session_id,
        &[
            DetectedFileInsert {
                path: "/tmp/example/a.txt".into(),
                size_bytes: 5,
                allocated_bytes: Some(4096),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            },
            DetectedFileInsert {
                path: "/tmp/example/sub/b.txt".into(),
                size_bytes: 20,
                allocated_bytes: Some(4096),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            },
            DetectedFileInsert {
                path: "/tmp/example/sub/c.bin".into(),
                size_bytes: 7,
                allocated_bytes: Some(4096),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            },
            DetectedFileInsert {
                path: "/tmp/example/skipped.txt".into(),
                size_bytes: 100,
                allocated_bytes: None,
                sha256: None,
                skip_reason: Some("symlink".into()),
                analysis_status: "skipped".into(),
            },
        ],
        &[
            metadata("/tmp/example/a.txt", "a.txt", Some("txt"), 5),
            metadata("/tmp/example/sub/b.txt", "b.txt", Some("txt"), 20),
            metadata("/tmp/example/sub/c.bin", "c.bin", Some("bin"), 7),
        ],
    )
    .unwrap();

    let folders = db.disk_folder_totals(&session_id, 10).unwrap();
    assert_eq!(folders.len(), 2);
    assert_eq!(folders[0].path, "/tmp/example/sub");
    assert_eq!(folders[0].file_count, 2);
    assert_eq!(folders[0].size_bytes, 27);
    assert_eq!(folders[1].path, "/tmp/example");
    assert_eq!(folders[1].file_count, 1);
    assert_eq!(folders[1].size_bytes, 5);

    let types = db.disk_type_totals(&session_id).unwrap();
    assert_eq!(types.len(), 2);
    assert_eq!(types[0].extension, "txt");
    assert_eq!(types[0].file_count, 2);
    assert_eq!(types[0].size_bytes, 25);
    assert_eq!(types[1].extension, "bin");
    assert_eq!(types[1].size_bytes, 7);
}

fn metadata(path: &str, name: &str, extension: Option<&str>, size_bytes: i64) -> FileMetadataInsert {
    FileMetadataInsert {
        path: path.into(),
        name: name.into(),
        extension: extension.map(str::to_string),
        size_bytes,
        allocated_bytes: Some(4096),
        created_at_fs: None,
        modified_at_fs: None,
        accessed_at_fs: None,
        sha256: None,
        volume_serial: Some("1".into()),
        file_index: Some(path.into()),
        hardlink_count: Some(1),
        file_type: "file".into(),
        analysis_status: "metadata".into(),
    }
}
