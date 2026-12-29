use ryvexel_db::{
    DetectedFileRecord, DiskFolderTotal, DiskTypeTotal, DuplicateGroupRecord, ScanSessionRecord,
};

use crate::file_intelligence::{load_snapshot, GroupingSnapshot};
use crate::threat_detection::{load_snapshot as load_threat_snapshot, ThreatScanSnapshot};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::error::AppError;
use crate::scan_profiles::{scan_profile, ScanProfile};
use crate::scanner::{
    cancel_task, pause_task, resume_directory_task, start_directory_task, start_profile_task,
};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDirectoryRequest {
    pub root: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartProfileRequest {
    pub kind: String,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub confirm_all_volumes: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRequest {
    pub session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResultsRequest {
    pub session_id: String,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartTaskResponse {
    pub session_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResultsResponse {
    pub session: ScanSessionRecord,
    pub total_files: i64,
    pub files: Vec<DetectedFileRecord>,
    pub threat_scan: Option<ThreatScanSnapshot>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskAnalysisResponse {
    pub session: ScanSessionRecord,
    pub total_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub files: Vec<DetectedFileRecord>,
    pub listed_file_count: i64,
    pub stored_file_count: i64,
    pub largest_folders: Vec<DiskFolderTotal>,
    pub type_totals: Vec<DiskTypeTotal>,
    pub duplicates: Vec<DuplicateGroupRecord>,
    pub grouping: Option<GroupingSnapshot>,
    pub threat_detection: &'static str,
}

#[tauri::command(async)]
pub fn start_scan(
    app: AppHandle,
    request: StartDirectoryRequest,
) -> Result<StartTaskResponse, AppError> {
    let session_id = start_directory_task(app, "custom", &request.root, false)?;
    Ok(StartTaskResponse { session_id })
}

#[tauri::command(async)]
pub fn get_scan_profiles() -> Result<Vec<ScanProfile>, AppError> {
    let quick = scan_profile("quick").map_err(|message| AppError::new("INTERNAL", &message, None))?;
    let full = scan_profile("full").map_err(|message| AppError::new("INTERNAL", &message, None))?;
    Ok(vec![quick, full])
}

#[tauri::command(async)]
pub fn start_profile_scan(
    app: AppHandle,
    request: StartProfileRequest,
) -> Result<StartTaskResponse, AppError> {
    let session_id = match profile_scope(&request)? {
        Some(root) => start_directory_task(app, &request.kind, root, false)?,
        None => start_profile_task(app, &request.kind)?,
    };
    Ok(StartTaskResponse { session_id })
}

/// Returns the explicit root, or `None` for the host-wide profile.
fn profile_scope(request: &StartProfileRequest) -> Result<Option<&str>, AppError> {
    if !matches!(request.kind.as_str(), "quick" | "full") {
        return Err(AppError::invalid_argument("Scan profile must be quick or full."));
    }
    if let Some(root) = request.root.as_deref() {
        return Ok(Some(root));
    }
    if request.kind == "full" && !request.confirm_all_volumes {
        return Err(AppError::new(
            "FULL_SCAN_CONFIRMATION_REQUIRED",
            "A full scan can read every mounted volume and may take a long time. Select a specific directory, or explicitly confirm scanning all mounted volumes.",
            None,
        ));
    }
    Ok(None)
}

#[tauri::command(async)]
pub fn start_disk_analysis(
    app: AppHandle,
    request: StartDirectoryRequest,
) -> Result<StartTaskResponse, AppError> {
    let session_id = start_directory_task(app, "disk", &request.root, true)?;
    Ok(StartTaskResponse { session_id })
}

#[tauri::command(async)]
pub fn cancel_scan(state: State<AppState>, request: SessionRequest) -> Result<(), AppError> {
    cancel_task(&state, &request.session_id)
}

#[tauri::command(async)]
pub fn pause_scan(state: State<AppState>, request: SessionRequest) -> Result<(), AppError> {
    pause_task(&state, &request.session_id)
}

#[tauri::command(async)]
pub fn resume_scan(app: tauri::AppHandle, request: SessionRequest) -> Result<(), AppError> {
    resume_directory_task(app, &request.session_id)
}

#[tauri::command(async)]
pub fn get_scan_status(
    state: State<AppState>,
    request: SessionRequest,
) -> Result<ScanSessionRecord, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    db.get_scan_session(&request.session_id)?
        .ok_or_else(|| AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None))
}

#[tauri::command(async)]
pub fn get_scan_results(
    state: State<AppState>,
    request: ScanResultsRequest,
) -> Result<ScanResultsResponse, AppError> {
    let limit = request.limit.unwrap_or(100).clamp(1, 500);
    let offset = request.offset.unwrap_or(0).max(0);
    let query = request.query.as_deref().unwrap_or("").trim();
    if query.len() > 256 {
        return Err(AppError::invalid_argument("The search text is too long."));
    }
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    let session = db
        .get_scan_session(&request.session_id)?
        .ok_or_else(|| AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None))?;
    Ok(ScanResultsResponse {
        total_files: db.search_detected_file_count(&request.session_id, query)?,
        files: db.search_detected_files(&request.session_id, query, limit, offset)?,
        threat_scan: load_threat_snapshot(&db, &request.session_id)?,
        session,
    })
}

#[tauri::command(async)]
pub fn get_disk_analysis(
    state: State<AppState>,
    request: SessionRequest,
) -> Result<DiskAnalysisResponse, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    let session = db
        .get_scan_session(&request.session_id)?
        .ok_or_else(|| AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None))?;
    disk_analysis_response(&db, session)
}

fn disk_analysis_response(
    db: &ryvexel_db::Database,
    session: ScanSessionRecord,
) -> Result<DiskAnalysisResponse, AppError> {
    let (total_bytes, allocated_bytes) = db.session_size_totals(&session.id)?;
    let files = db.list_detected_files(&session.id, 100, 0)?;
    Ok(DiskAnalysisResponse {
        listed_file_count: files.len() as i64,
        stored_file_count: db.detected_file_count(&session.id)?,
        largest_folders: db.disk_folder_totals(&session.id, 20)?,
        type_totals: db.disk_type_totals(&session.id)?,
        duplicates: db.list_duplicate_groups(&session.id)?,
        grouping: load_snapshot(db, &session.id)?,
        files,
        session,
        total_bytes,
        allocated_bytes,
        threat_detection: "notRun",
    })
}

#[tauri::command(async)]
pub fn get_latest_disk_analysis(
    state: State<AppState>,
) -> Result<Option<DiskAnalysisResponse>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    let Some(session) = db.latest_session_of_kind("disk")? else {
        return Ok(None);
    };
    Ok(Some(disk_analysis_response(&db, session)?))
}

#[tauri::command(async)]
pub fn get_latest_scan(state: State<AppState>) -> Result<Option<ScanResultsResponse>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    let Some(session) = db.latest_scanner_session()? else {
        return Ok(None);
    };
    Ok(Some(ScanResultsResponse {
        total_files: db.detected_file_count(&session.id)?,
        files: db.list_detected_files(&session.id, 100, 0)?,
        threat_scan: load_threat_snapshot(&db, &session.id)?,
        session,
    }))
}

#[tauri::command(async)]
pub fn find_duplicates(
    state: State<AppState>,
    request: SessionRequest,
) -> Result<Vec<DuplicateGroupRecord>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("INTERNAL", "The database lock is poisoned.", None))?;
    if db.get_scan_session(&request.session_id)?.is_none() {
        return Err(AppError::new(
            "INVALID_ARGUMENT",
            "Scan session was not found.",
            None,
        ));
    }
    Ok(db.list_duplicate_groups(&request.session_id)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: serde_json::Value) -> StartProfileRequest {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn full_scan_needs_confirmation_or_a_root() {
        let bare = parse(serde_json::json!({"kind": "full"}));
        assert_eq!(profile_scope(&bare).unwrap_err().code, "FULL_SCAN_CONFIRMATION_REQUIRED");
        let confirmed = parse(serde_json::json!({"kind": "full", "confirmAllVolumes": true}));
        assert_eq!(profile_scope(&confirmed).unwrap(), None);
        let scoped = parse(serde_json::json!({"kind": "full", "root": "/fixture"}));
        assert_eq!(profile_scope(&scoped).unwrap(), Some("/fixture"));
        // An empty root must stay a root, so validation rejects it.
        let empty = parse(serde_json::json!({"kind": "full", "root": "", "confirmAllVolumes": true}));
        assert_eq!(profile_scope(&empty).unwrap(), Some(""));
    }

    #[test]
    fn unknown_profiles_are_rejected() {
        let bad = parse(serde_json::json!({"kind": "disk", "confirmAllVolumes": true}));
        assert_eq!(profile_scope(&bad).unwrap_err().code, "INVALID_ARGUMENT");
        let quick = parse(serde_json::json!({"kind": "quick"}));
        assert_eq!(profile_scope(&quick).unwrap(), None);
    }
}
