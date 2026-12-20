use ryvexel_db::{Database, ScanSessionSummary};
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemOverview {
    /// Always `notCollected` in Foundation: disk, Defender, and process
    /// readings are not implemented yet. The UI must not invent numbers.
    pub data_status: &'static str,
    pub last_scan: Option<ScanSessionSummary>,
    pub scan_session_count: i64,
    pub threat_count: Option<i64>,
    pub drives: Vec<DriveSummary>,
    pub installed_app_count: Option<i64>,
    pub cleanable_bytes: Option<i64>,
    pub notes: Vec<String>,
    pub database_recovered_empty: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveSummary {
    pub name: String,
    pub total_bytes: i64,
    pub free_bytes: i64,
}

pub fn build_overview(db: &Database, database_recovered_empty: bool) -> Result<SystemOverview, AppError> {
    let last_scan = db.latest_scan_session()?;
    let scan_session_count = db.scan_session_count()?;
    let threat_count = if scan_session_count == 0 {
        None
    } else {
        let count: i64 = db.connection().query_row(
            "SELECT COUNT(*) FROM threat_detections WHERE status = 'open'",
            [],
            |row| row.get(0),
        )?;
        Some(count)
    };

    let mut notes = vec![
        "Drive sizes, installed applications, cleanup estimates, and protection status are not collected in this Foundation build.".into(),
        "No threat database or YARA rules are installed. An empty detection table is not a scan result.".into(),
    ];
    if database_recovered_empty {
        notes.insert(
            0,
            "The previous database failed an integrity check. A new empty database was created. Earlier history is unavailable.".into(),
        );
    }

    Ok(SystemOverview {
        data_status: "notCollected",
        last_scan,
        scan_session_count,
        threat_count,
        drives: Vec::new(),
        installed_app_count: None,
        cleanable_bytes: None,
        notes,
        database_recovered_empty,
    })
}
