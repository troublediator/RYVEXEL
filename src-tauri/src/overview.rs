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
    pub load_label: Option<String>,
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
    let app_count = db.list_installed_apps()?.len() as i64;
    let scan_session_count = db.scan_session_count()?;
    let threat_count = if db.latest_scanner_session()?.is_some() {
        Some(db.open_detection_count()?)
    } else {
        None
    };
    let drives = host_storage();
    let load_label = host_load();

    let mut notes = vec![
        "Dashboard values come from stored scans or from this host. No security percentage is calculated.".into(),
        if app_count > 0 {
            "Cleanable space stays unavailable because no system-wide cleanup estimate is collected.".into()
        } else {
            "Installed applications and cleanable space stay unavailable until those collections exist.".into()
        },
        "A stored finding count is not a claim that the machine is clean. The shipped indicator database and YARA rules are empty.".into(),
    ];
    if last_scan.is_some() {
        notes.push(
            "Last scan values come from a real local directory walk stored in SQLite.".into(),
        );
    }
    if !drives.is_empty() {
        notes.push("Disk space on this page is measured from this host.".into());
    }
    if load_label.is_some() {
        notes.push("System load on this page is measured from this host.".into());
    }
    if database_recovered_empty {
        notes.insert(
            0,
            "The previous database failed an integrity check. A new empty database was created. Earlier history is unavailable.".into(),
        );
    }

    let collected = app_count > 0 || last_scan.is_some() || !drives.is_empty() || load_label.is_some();
    Ok(SystemOverview {
        data_status: if collected { "partial" } else { "notCollected" },
        last_scan,
        scan_session_count,
        threat_count,
        drives,
        installed_app_count: (app_count > 0).then_some(app_count),
        cleanable_bytes: None,
        load_label,
        notes,
        database_recovered_empty,
    })
}

fn host_storage() -> Vec<DriveSummary> {
    crate::drives::list_mounted_filesystems()
        .filesystems
        .into_iter()
        .map(|item| DriveSummary {
            name: item.name,
            total_bytes: item.total_bytes,
            free_bytes: item.free_bytes,
        })
        .collect()
}

fn host_load() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/loadavg").ok()?;
        let load = text.split_whitespace().next()?;
        return Some(format!("This host (Linux) load average {load}"));
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_counts_stored_apps_and_ignores_disk_only_scans() {
        let db = Database::open_in_memory().unwrap();
        db.create_scan_session("disk", "balanced", "2026-12-21T00:00:00Z").unwrap();
        db.insert_installed_app(&ryvexel_db::InstalledAppInsert {
            source: "other".into(),
            name: "Fixture".into(),
            publisher: None,
            version: None,
            install_location: None,
            uninstall_command: None,
            estimated_size_bytes: None,
            app_type: None,
        })
        .unwrap();
        let overview = build_overview(&db, false).unwrap();
        assert_eq!(overview.installed_app_count, Some(1));
        assert!(overview.threat_count.is_none());
    }
}
