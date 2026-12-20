use ryvexel_db::{Database, ScanSessionSummary};
use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemOverview {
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

pub fn build_overview(
    db: &Database,
    database_recovered_empty: bool,
) -> Result<SystemOverview, AppError> {
    let last_scan = db.latest_scan_session()?;
    let scan_session_count = db.scan_session_count()?;
    // Threat detection is not installed. A completed directory walk is not
    // evidence that the machine has zero threats.
    let threat_count = None;
    let _ = scan_session_count;

    let mut notes = vec![
        "Drive enumeration, installed applications, cleanup estimates, and protection status are not collected yet.".into(),
        "Threat detection does not promise complete detection. The shipped indicator database and YARA rules are empty. A stored finding count is not a claim that the machine is clean.".into(),
    ];
    if last_scan.is_some() {
        notes.push(
            "Last scan values come from a real local directory walk stored in SQLite.".into(),
        );
    }
    if database_recovered_empty {
        notes.insert(
            0,
            "The previous database failed an integrity check. A new empty database was created. Earlier history is unavailable.".into(),
        );
    }

    Ok(SystemOverview {
        data_status: if last_scan.is_some() {
            "partial"
        } else {
            "notCollected"
        },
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
