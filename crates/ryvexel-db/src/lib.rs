mod error;
mod groups;
mod history;
mod integrity;
mod migrate;
mod quarantine;
mod scans;
mod settings;
mod threats;

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use time::OffsetDateTime;

pub use error::DbError;
pub use history::{
    CleanupHistoryRecord, HistoryLimits, HistorySnapshot, QuarantineHistoryRecord,
};
pub use groups::{
    AppFileGroupInsert, AppFileGroupMemberInsert, AppFileGroupMemberRecord, AppFileGroupRecord,
    InstalledAppInsert, InstalledAppRecord, SessionGroupFile,
};
pub use integrity::{check_integrity, foreign_keys_enabled};
pub use migrate::{apply_migrations, SCHEMA_VERSION};
pub use quarantine::{QuarantineInsert, QuarantineItemRecord};
pub use scans::{
    DetectedFileInsert, DetectedFileRecord, DiskFolderTotal, DiskTypeTotal, DuplicateGroupInsert,
    DuplicateGroupRecord, FileMetadataInsert, ScanSessionRecord,
};
pub use settings::{AppSettings, SettingsPatch, DEFAULT_UI_LANGUAGE};
pub use threats::{SessionAnalysisFile, ThreatDetectionInsert, ThreatDetectionRecord};

#[derive(Debug)]
pub struct Database {
    conn: Connection,
    path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenOutcome {
    pub recovered_empty: bool,
    pub quarantined_path: Option<PathBuf>,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        let mut db = Self {
            conn,
            path: Some(path),
        };
        db.prepare()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let mut db = Self { conn, path: None };
        db.prepare()?;
        Ok(db)
    }

    /// Open the database. If integrity fails, rename the damaged file and
    /// create an empty database. History from the damaged file is not shown.
    pub fn open_or_recover(path: impl AsRef<Path>) -> Result<(Self, OpenOutcome), DbError> {
        let path = path.as_ref().to_path_buf();
        match Self::open(&path) {
            Ok(db) => Ok((
                db,
                OpenOutcome {
                    recovered_empty: false,
                    quarantined_path: None,
                },
            )),
            Err(err) if path.exists() && is_damage(&err) => {
                let stamp = OffsetDateTime::now_utc().unix_timestamp();
                let quarantined = path.with_extension(format!("sqlite.corrupt-{stamp}"));
                fs::rename(&path, &quarantined)?;
                // A leftover WAL must not be replayed into the new database.
                for suffix in ["-wal", "-shm"] {
                    let sidecar = |base: &Path| {
                        let mut name = base.as_os_str().to_os_string();
                        name.push(suffix);
                        PathBuf::from(name)
                    };
                    let old = sidecar(&path);
                    if old.exists() {
                        fs::rename(&old, sidecar(&quarantined))?;
                    }
                }
                let db = Self::open(&path)?;
                Ok((
                    db,
                    OpenOutcome {
                        recovered_empty: true,
                        quarantined_path: Some(quarantined),
                    },
                ))
            }
            Err(err) => Err(err),
        }
    }

    fn prepare(&mut self) -> Result<(), DbError> {
        self.conn.pragma_update(None, "foreign_keys", "ON")?;
        self.conn.pragma_update(None, "journal_mode", "WAL")?;
        apply_migrations(&self.conn)?;
        check_integrity(&self.conn)?;
        if !foreign_keys_enabled(&self.conn)? {
            return Err(DbError::Unavailable(
                "SQLite foreign keys could not be enabled".into(),
            ));
        }
        self.seed_default_settings()?;
        Ok(())
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn schema_version(&self) -> Result<i32, DbError> {
        let version = self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?;
        Ok(version)
    }

    pub fn table_names(&self) -> Result<Vec<String>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?;
        let names = stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(names)
    }

    fn seed_default_settings(&self) -> Result<(), DbError> {
        let defaults = AppSettings::default();
        self.write_setting_if_absent("load_mode", &defaults.load_mode)?;
        self.write_setting_if_absent(
            "history_session_limit",
            &defaults.history_session_limit.to_string(),
        )?;
        self.write_setting_if_absent(
            "history_max_age_days",
            &defaults.history_max_age_days.to_string(),
        )?;
        self.write_setting_if_absent(
            "hide_store_block",
            if defaults.hide_store_block {
                "true"
            } else {
                "false"
            },
        )?;
        self.write_setting_if_absent("ui_language", &defaults.ui_language)?;
        Ok(())
    }

    fn write_setting_if_absent(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            params![key, value, utc_now()],
        )?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, DbError> {
        let load_mode = self.read_setting("load_mode")?;
        let history_session_limit = self
            .read_setting("history_session_limit")?
            .parse::<i64>()
            .map_err(|_| {
                DbError::InvalidSettings("stored history_session_limit is not an integer".into())
            })?;
        let history_max_age_days = self
            .read_setting("history_max_age_days")?
            .parse::<i64>()
            .map_err(|_| {
                DbError::InvalidSettings("stored history_max_age_days is not an integer".into())
            })?;
        let hide_store_block = match self.read_setting("hide_store_block")?.as_str() {
            "true" => true,
            "false" => false,
            other => {
                return Err(DbError::InvalidSettings(format!(
                    "stored hide_store_block is not a boolean: {other}"
                )))
            }
        };
        // Older databases may lack ui_language; seed the default and continue.
        let ui_language = match self.read_setting("ui_language") {
            Ok(value) => value,
            Err(DbError::Unavailable(_)) => {
                self.write_setting_if_absent("ui_language", DEFAULT_UI_LANGUAGE)?;
                DEFAULT_UI_LANGUAGE.to_string()
            }
            Err(err) => return Err(err),
        };
        let settings = AppSettings {
            load_mode,
            history_session_limit,
            history_max_age_days,
            hide_store_block,
            ui_language,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn update_settings(&self, patch: SettingsPatch) -> Result<AppSettings, DbError> {
        let current = self.get_settings()?;
        let next = patch.apply(&current)?;
        let tx = self.conn.unchecked_transaction()?;
        write_setting(&tx, "load_mode", &next.load_mode)?;
        write_setting(
            &tx,
            "history_session_limit",
            &next.history_session_limit.to_string(),
        )?;
        write_setting(
            &tx,
            "history_max_age_days",
            &next.history_max_age_days.to_string(),
        )?;
        write_setting(
            &tx,
            "hide_store_block",
            if next.hide_store_block {
                "true"
            } else {
                "false"
            },
        )?;
        write_setting(&tx, "ui_language", &next.ui_language)?;
        tx.commit()?;
        Ok(next)
    }

    fn read_setting(&self, key: &str) -> Result<String, DbError> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => {
                    DbError::Unavailable(format!("setting {key} is missing"))
                }
                other => DbError::from(other),
            })
    }

    pub fn scan_session_count(&self) -> Result<i64, DbError> {
        let count = self
            .conn
            .query_row("SELECT COUNT(*) FROM scan_sessions", [], |row| row.get(0))?;
        Ok(count)
    }

    pub fn latest_scan_session(&self) -> Result<Option<ScanSessionSummary>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, status, started_at, finished_at, files_checked, files_skipped, threats_found
             FROM scan_sessions
             ORDER BY started_at DESC, rowid DESC
             LIMIT 1",
        )?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            Ok(Some(ScanSessionSummary {
                id: row.get(0)?,
                kind: row.get(1)?,
                status: row.get(2)?,
                started_at: row.get(3)?,
                finished_at: row.get(4)?,
                files_checked: row.get(5)?,
                files_skipped: row.get(6)?,
                threats_found: row.get(7)?,
            }))
        } else {
            Ok(None)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSessionSummary {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub files_checked: i64,
    pub files_skipped: i64,
    pub threats_found: i64,
}

/// Only real damage justifies replacing the database. A newer schema, a busy
/// lock, missing permissions or a full disk must leave the file in place.
fn is_damage(err: &DbError) -> bool {
    match err {
        DbError::Integrity(_) => true,
        DbError::Sqlite(inner) => sqlite_reports_damage(inner),
        _ => false,
    }
}

pub(crate) fn sqlite_reports_damage(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
    )
}

pub(crate) fn sqlite_is_transient(err: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::*;
    matches!(
        err.sqlite_error_code(),
        Some(DatabaseBusy | DatabaseLocked | ReadOnly | SystemIoFailure | DiskFull | CannotOpen | PermissionDenied)
    )
}

fn write_setting(conn: &Connection, key: &str, value: &str) -> Result<(), DbError> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, utc_now()],
    )?;
    Ok(())
}

pub(crate) fn utc_now() -> String {
    OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}
