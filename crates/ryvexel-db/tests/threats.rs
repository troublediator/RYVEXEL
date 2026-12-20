use ryvexel_db::{Database, ThreatDetectionInsert};

#[test]
fn threat_detections_persist_and_update_session_count() {
    let db = Database::open_in_memory().unwrap();
    let session = db
        .create_scan_session("custom", "balanced", "2026-12-21T00:00:00Z")
        .unwrap();
    db.replace_threat_detections(
        &session,
        &[ThreatDetectionInsert {
            category: "unknown_suspicious_executable".into(),
            severity: "medium".into(),
            confidence: "low".into(),
            path: "/tmp/fixture.exe".into(),
            sha256: Some("abc".into()),
            reasons_json: "[\"synthetic fixture\"]".into(),
            rule_source: "pe-static".into(),
            wording: "Suspicious indicator.".into(),
        }],
    )
    .unwrap();
    let stored = db.list_threat_detections(&session).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].wording, "Suspicious indicator.");
    assert_eq!(stored[0].severity, "medium");
    assert_eq!(stored[0].confidence, "low");
    assert_eq!(
        db.get_scan_session(&session)
            .unwrap()
            .unwrap()
            .threats_found,
        1
    );
    assert_eq!(db.open_detection_count().unwrap(), 1);
}
