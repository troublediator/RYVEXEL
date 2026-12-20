use ryvexel_db::{
    Database, DetectedFileInsert, QuarantineInsert, SettingsPatch, ThreatDetectionInsert,
};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

fn stamp(days_ago: i64) -> String {
    (OffsetDateTime::now_utc() - Duration::days(days_ago))
        .format(&Rfc3339)
        .unwrap()
}

fn finish_session(db: &Database, kind: &str, started_at: &str, files: i64) -> String {
    let id = db
        .create_scan_session(kind, "balanced", started_at)
        .unwrap();
    if files > 0 {
        db.insert_walk_batch(
            &id,
            &[DetectedFileInsert {
                path: format!("/tmp/{id}.txt"),
                size_bytes: 4,
                allocated_bytes: Some(4),
                sha256: None,
                skip_reason: None,
                analysis_status: "metadata".into(),
            }],
            &[],
        )
        .unwrap();
    }
    db.finish_scan_session(
        &id,
        "completed",
        started_at,
        files,
        0,
        None,
        None,
    )
    .unwrap();
    id
}

#[test]
fn empty_history_lists_no_invented_records() {
    let db = Database::open_in_memory().unwrap();
    let history = db.history_snapshot().unwrap();
    assert!(history.sessions.is_empty());
    assert!(history.detections.is_empty());
    assert!(history.cleanups.is_empty());
    assert!(history.quarantines.is_empty());
    assert_eq!(history.limits.session_limit, 50);
    assert_eq!(history.limits.max_age_days, 90);
}

#[test]
fn history_returns_stored_scan_detection_cleanup_and_quarantine_rows() {
    let db = Database::open_in_memory().unwrap();
    let session = finish_session(&db, "custom", &stamp(0), 1);
    db.replace_threat_detections(
        &session,
        &[ThreatDetectionInsert {
            category: "unknown_suspicious_executable".into(),
            severity: "medium".into(),
            confidence: "low".into(),
            path: "/tmp/fixture.exe".into(),
            sha256: Some("abc".into()),
            reasons_json: "[]".into(),
            rule_source: "local".into(),
            wording: "Suspicious indicator.".into(),
        }],
    )
    .unwrap();
    let preview = db
        .insert_cleanup_history("preview", "{\"root\":\"/tmp\"}", "previewed")
        .unwrap();
    db.finish_cleanup_history(&preview, "{}", 12, 1, 0, "completed")
        .unwrap();
    db.insert_quarantine_item(&QuarantineInsert {
        id: "q-1".into(),
        original_path: "/tmp/sample.bin".into(),
        stored_path: "/tmp/store/q-1".into(),
        sha256: "abc".into(),
        size_bytes: 4,
        reason: "synthetic".into(),
        detection_id: None,
        metadata_json: "{}".into(),
    })
    .unwrap();

    let history = db.history_snapshot().unwrap();
    assert_eq!(history.sessions.len(), 1);
    assert_eq!(history.sessions[0].id, session);
    assert_eq!(history.detections.len(), 1);
    assert_eq!(history.detections[0].wording, "Suspicious indicator.");
    assert_eq!(history.cleanups.len(), 1);
    assert_eq!(history.cleanups[0].bytes_freed, Some(12));
    assert_eq!(history.quarantines.len(), 1);
    assert_eq!(history.quarantines[0].original_path, "/tmp/sample.bin");
}

#[test]
fn history_respects_session_limit_and_age_and_prunes_raw_file_rows() {
    let db = Database::open_in_memory().unwrap();
    db.update_settings(SettingsPatch {
        history_session_limit: Some(1),
        history_max_age_days: Some(1),
        ..Default::default()
    })
    .unwrap();

    let recent = finish_session(&db, "disk", &stamp(0), 1);
    let older_stamp = (OffsetDateTime::now_utc() - Duration::hours(2))
        .format(&Rfc3339)
        .unwrap();
    let older_recent = finish_session(&db, "custom", &older_stamp, 1);
    let ancient = finish_session(&db, "custom", &stamp(10), 1);

    let history = db.history_snapshot().unwrap();
    assert_eq!(history.sessions.len(), 1);
    assert_eq!(history.sessions[0].id, recent);
    assert!(history
        .sessions
        .iter()
        .all(|session| session.id != ancient && session.id != older_recent));
    assert_eq!(db.detected_file_count(&recent).unwrap(), 1);
    assert_eq!(db.detected_file_count(&older_recent).unwrap(), 0);
    assert!(db.get_scan_session(&ancient).unwrap().is_none());
    assert_eq!(history.limits.session_limit, 1);
    assert_eq!(history.limits.max_age_days, 1);
}
