use ryvexel_db::{Database, DetectedFileInsert, FileMetadataInsert, ThreatDetectionInsert};

const T0: &str = "2026-12-21T00:00:00Z";

fn store(db: &Database, session: &str, path: &str, ext: &str) {
    db.insert_walk_batch(
        session,
        &[DetectedFileInsert {
            path: path.into(),
            size_bytes: 3,
            allocated_bytes: None,
            sha256: None,
            skip_reason: None,
            analysis_status: "metadata".into(),
        }],
        &[FileMetadataInsert {
            path: path.into(),
            name: path.into(),
            extension: Some(ext.into()),
            size_bytes: 3,
            allocated_bytes: None,
            created_at_fs: None,
            modified_at_fs: None,
            accessed_at_fs: None,
            sha256: None,
            volume_serial: None,
            file_index: None,
            hardlink_count: None,
            file_type: "file".into(),
            analysis_status: "metadata".into(),
        }],
    )
    .unwrap();
}

#[test]
fn interrupted_sessions_fail_and_paused_sessions_survive() {
    let db = Database::open_in_memory().unwrap();
    let running = db.create_scan_session("full", "balanced", T0).unwrap();
    db.update_scan_progress(&running, 7, 1).unwrap();
    let paused = db.create_scan_session("custom", "balanced", T0).unwrap();
    db.save_paused_checkpoint(&paused, "{}", 2, 0).unwrap();

    assert_eq!(db.fail_interrupted_sessions("2026-12-22T00:00:00Z").unwrap(), 1);
    let closed = db.get_scan_session(&running).unwrap().unwrap();
    assert_eq!(closed.status, "failed");
    assert_eq!(closed.error_code.as_deref(), Some("SCAN_INTERRUPTED"));
    assert_eq!(closed.files_checked, 7);
    assert!(closed.finished_at.is_some());
    assert_eq!(db.scan_checkpoint(&paused).unwrap().as_deref(), Some("{}"));

    let newer = db.create_scan_session("custom", "balanced", "2026-12-23T00:00:00Z").unwrap();
    db.finish_scan_session(&newer, "completed", T0, 0, 0, None, None).unwrap();
    assert_eq!(db.latest_scanner_session().unwrap().unwrap().id, paused);

    db.finish_scan_session(&paused, "cancelled", T0, 2, 0, None, None).unwrap();
    assert_eq!(db.scan_checkpoint(&paused).unwrap(), None);
    assert_eq!(db.latest_scanner_session().unwrap().unwrap().id, newer);
}

#[test]
fn search_is_literal_and_paged() {
    let db = Database::open_in_memory().unwrap();
    let id = db.create_scan_session("custom", "balanced", T0).unwrap();
    for path in ["/x/Alpha_1.txt", "/x/alpha_2.txt", "/x/beta.txt"] {
        store(&db, &id, path, "txt");
    }
    assert_eq!(db.search_detected_file_count(&id, "ALPHA").unwrap(), 2);
    assert_eq!(db.search_detected_file_count(&id, "%").unwrap(), 0);
    assert_eq!(db.search_detected_file_count(&id, "").unwrap(), 3);
    assert_eq!(db.search_detected_files(&id, "alpha", 1, 1).unwrap().len(), 1);
}

#[test]
fn totals_merge_extension_case_and_keep_drive_root() {
    let db = Database::open_in_memory().unwrap();
    let id = db.create_scan_session("disk", "balanced", T0).unwrap();
    store(&db, &id, r"D:\a.TXT", "TXT");
    store(&db, &id, r"D:\b.txt", "txt");
    let types = db.disk_type_totals(&id).unwrap();
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].file_count, 2);
    assert_eq!(db.disk_folder_totals(&id, 5).unwrap()[0].path, r"D:\");

    db.update_file_analyses(&id, &[(r"D:\b.txt".into(), Some("abc".into()), "hashed".into())])
        .unwrap();
    db.update_file_analyses(&id, &[(r"D:\b.txt".into(), None, "again".into())]).unwrap();
    let row = &db.search_detected_files(&id, "b.txt", 1, 0).unwrap()[0];
    assert_eq!(row.sha256.as_deref(), Some("abc"));
    assert_eq!(row.analysis_status, "again");
}

#[test]
fn repeated_scans_do_not_inflate_open_findings() {
    let db = Database::open_in_memory().unwrap();
    for _ in 0..2 {
        let id = db.create_scan_session("custom", "balanced", T0).unwrap();
        db.replace_threat_detections(&id, &[ThreatDetectionInsert {
            category: "c".into(),
            severity: "low".into(),
            confidence: "low".into(),
            path: "/x/a.exe".into(),
            sha256: None,
            reasons_json: "[]".into(),
            rule_source: "test".into(),
            wording: "w".into(),
        }])
        .unwrap();
    }
    assert_eq!(db.open_detection_count().unwrap(), 1);
}

#[test]
fn recovery_leaves_a_newer_database_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ryvexel.sqlite");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE keep(x); PRAGMA user_version = 99;").unwrap();
    }
    let err = Database::open_or_recover(&path).unwrap_err();
    assert_eq!(err.code(), "DATABASE_MIGRATION_FAILED");
    let conn = rusqlite::Connection::open(&path).unwrap();
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, 99);
}
