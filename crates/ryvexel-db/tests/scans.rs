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
