use ryvexel_db::{foreign_keys_enabled, AppSettings, Database, SettingsPatch, SCHEMA_VERSION};
use rusqlite::Connection;
use tempfile::tempdir;

const REQUIRED_TABLES: &[&str] = &[
    "app_file_group_members",
    "app_file_groups",
    "cleanup_history",
    "detected_files",
    "duplicate_group_members",
    "duplicate_groups",
    "file_metadata",
    "installed_apps",
    "quarantine_items",
    "scan_profiles",
    "scan_results",
    "scan_sessions",
    "settings",
    "system_snapshots",
    "threat_detections",
];

#[test]
fn empty_database_migrates_to_latest_schema() {
    let db = Database::open_in_memory().expect("open");
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    assert!(foreign_keys_enabled(db.connection()).unwrap());
    let tables = db.table_names().unwrap();
    for name in REQUIRED_TABLES {
        assert!(
            tables.iter().any(|table| table == name),
            "missing table {name}"
        );
    }
}

#[test]
fn migrations_are_idempotent() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ryvexel.sqlite");
    {
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    }
    let db = Database::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(db.table_names().unwrap().len(), REQUIRED_TABLES.len());
}

#[test]
fn settings_persist_across_reopen() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ryvexel.sqlite");
    {
        let db = Database::open(&path).unwrap();
        let defaults = db.get_settings().unwrap();
        assert_eq!(defaults, AppSettings::default());
        db.update_settings(SettingsPatch {
            load_mode: Some("low".into()),
            history_session_limit: Some(12),
            history_max_age_days: Some(30),
            hide_store_block: Some(true),
            ui_language: Some("en".into()),
        })
        .unwrap();
    }
    let db = Database::open(&path).unwrap();
    let stored = db.get_settings().unwrap();
    assert_eq!(stored.load_mode, "low");
    assert_eq!(stored.history_session_limit, 12);
    assert_eq!(stored.history_max_age_days, 30);
    assert_eq!(stored.ui_language, "en");
}

#[test]
fn ui_language_defaults_to_russian_and_persists() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.get_settings().unwrap().ui_language, "ru");
    db.update_settings(SettingsPatch {
        ui_language: Some("en".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(db.get_settings().unwrap().ui_language, "en");
    let err = db
        .update_settings(SettingsPatch {
            ui_language: Some("de".into()),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_ARGUMENT");
}

#[test]
fn invalid_settings_are_rejected() {
    let db = Database::open_in_memory().unwrap();
    let err = db
        .update_settings(SettingsPatch {
            load_mode: Some("turbo".into()),
            ..SettingsPatch::default()
        })
        .unwrap_err();
    assert_eq!(err.code(), "INVALID_ARGUMENT");
}

#[test]
fn foreign_keys_reject_orphan_scan_results() {
    let db = Database::open_in_memory().unwrap();
    let err = db.connection().execute(
        "INSERT INTO scan_results (id, session_id, metric, value_json) VALUES ('r1', 'missing', 'files', '{}')",
        [],
    );
    assert!(err.is_err());
}

#[test]
fn check_constraint_rejects_unknown_session_status() {
    let db = Database::open_in_memory().unwrap();
    let err = db.connection().execute(
        "INSERT INTO scan_sessions (id, kind, status, load_mode, started_at)
         VALUES ('s1', 'custom', 'invented', 'balanced', '2026-12-21T00:00:00Z')",
        [],
    );
    assert!(err.is_err());
}

#[test]
fn integrity_check_fails_on_corrupt_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("broken.sqlite");
    std::fs::write(&path, b"this is not a sqlite database").unwrap();
    let err = Database::open(&path).unwrap_err();
    assert!(
        matches!(
            err.code(),
            "DATABASE_INTEGRITY_FAILED" | "DATABASE_ERROR" | "DATABASE_MIGRATION_FAILED"
        ),
        "unexpected code {}",
        err.code()
    );
}

#[test]
fn recover_replaces_corrupt_database_and_does_not_keep_old_file_as_current() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ryvexel.sqlite");
    std::fs::write(&path, b"corrupt").unwrap();
    let (db, outcome) = Database::open_or_recover(&path).unwrap();
    assert!(outcome.recovered_empty);
    assert!(outcome.quarantined_path.unwrap().exists());
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(db.scan_session_count().unwrap(), 0);
}

#[test]
fn newer_schema_is_rejected() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("future.sqlite");
    {
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
    }
    let err = Database::open(&path).unwrap_err();
    assert_eq!(err.code(), "DATABASE_MIGRATION_FAILED");
}
