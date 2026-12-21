use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use ryvexel_db::{DetectedFileInsert, DuplicateGroupInsert, FileMetadataInsert};
use ryvexel_paths::{
    find_duplicates, validate_directory_root, walk_directory, DuplicateCandidate, WalkOptions,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::events;
use crate::state::{ActiveTask, AppState};

const BATCH: usize = 64;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressPayload {
    pub session_id: String,
    pub current_path: String,
    pub files_checked: u64,
    pub files_skipped: u64,
    pub status: String,
}

pub fn utc_now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

pub fn start_directory_task(
    app: AppHandle,
    kind: &str,
    root: &str,
    compute_duplicates: bool,
) -> Result<String, AppError> {
    let root = validate_directory_root(root).map_err(path_error)?;
    let root_display = root.display().to_string();
    let state = app.state::<AppState>();
    {
        let active = state.active_task.lock().map_err(poisoned)?;
        if active.is_some() {
            return Err(AppError::new(
                "TASK_ALREADY_RUNNING",
                "Another directory task is already running.",
                None,
            ));
        }
    }

    let load_mode = {
        let db = state.db.lock().map_err(poisoned)?;
        db.get_settings()?.load_mode
    };
    let session_id = {
        let db = state.db.lock().map_err(poisoned)?;
        db.create_scan_session(kind, &load_mode, &utc_now())?
    };

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.active_task.lock().map_err(poisoned)?;
        *active = Some(ActiveTask {
            session_id: session_id.clone(),
            cancel: Arc::clone(&cancel),
        });
    }

    let started = ProgressPayload {
        session_id: session_id.clone(),
        current_path: root_display.clone(),
        files_checked: 0,
        files_skipped: 0,
        status: "running".into(),
    };
    let _ = app.emit(events::SCAN_STARTED, &started);
    if kind == "disk" {
        let _ = app.emit(events::DISK_PROGRESS, &started);
    }

    let worker_app = app.clone();
    let worker_session = session_id.clone();
    let worker_kind = kind.to_string();
    std::thread::spawn(move || {
        run_walk(
            worker_app,
            worker_session,
            root_display,
            worker_kind,
            compute_duplicates,
            cancel,
        );
    });

    Ok(session_id)
}

pub fn cancel_task(state: &AppState, session_id: &str) -> Result<(), AppError> {
    let active = state.active_task.lock().map_err(poisoned)?;
    match active.as_ref() {
        Some(task) if task.session_id == session_id => {
            task.cancel.store(true, Ordering::Relaxed);
            Ok(())
        }
        Some(_) => Err(AppError::new(
            "INVALID_ARGUMENT",
            "The requested session is not the running task.",
            None,
        )),
        None => Err(AppError::new(
            "INVALID_ARGUMENT",
            "No directory task is running.",
            None,
        )),
    }
}

fn run_walk(
    app: AppHandle,
    session_id: String,
    root: String,
    kind: String,
    compute_duplicates: bool,
    cancel: Arc<AtomicBool>,
) {
    let mut pending_files = Vec::new();
    let mut pending_meta = Vec::new();
    let mut files_checked = 0_i64;
    let mut files_skipped = 0_i64;
    let mut candidates = Vec::new();

    let walk_result = walk_directory(
        &root,
        &WalkOptions {
            max_depth: None,
            progress_interval: Duration::from_millis(250),
        },
        &cancel,
        |item| {
            let skipped = item.skip_reason.is_some();
            if skipped {
                files_skipped += 1;
            } else {
                files_checked += 1;
                candidates.push(DuplicateCandidate {
                    path: item.metadata.path.clone(),
                    size_bytes: item.metadata.size_bytes,
                    identity: item.metadata.identity.clone(),
                });
            }
            pending_files.push(DetectedFileInsert {
                path: item.metadata.path.clone(),
                size_bytes: item.metadata.size_bytes as i64,
                allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                sha256: None,
                skip_reason: item.skip_reason.clone(),
                analysis_status: if skipped { "skipped" } else { "metadata" }.into(),
            });
            pending_meta.push(FileMetadataInsert {
                path: item.metadata.path.clone(),
                name: item.metadata.name.clone(),
                extension: item.metadata.extension.clone(),
                size_bytes: item.metadata.size_bytes as i64,
                allocated_bytes: item.metadata.allocated_bytes.map(|value| value as i64),
                created_at_fs: item.metadata.created_at_fs.clone(),
                modified_at_fs: item.metadata.modified_at_fs.clone(),
                accessed_at_fs: item.metadata.accessed_at_fs.clone(),
                sha256: None,
                volume_serial: item
                    .metadata
                    .identity
                    .as_ref()
                    .map(|identity| identity.volume.clone()),
                file_index: item
                    .metadata
                    .identity
                    .as_ref()
                    .map(|identity| identity.index.clone()),
                hardlink_count: item.metadata.hardlink_count.map(|value| value as i64),
                file_type: if item.metadata.is_symlink {
                    "symlink"
                } else if item.metadata.is_dir {
                    "directory"
                } else {
                    "file"
                }
                .into(),
                analysis_status: if skipped { "skipped" } else { "metadata" }.into(),
            });
            if pending_files.len() >= BATCH {
                let _ = flush_batch(&app, &session_id, &mut pending_files, &mut pending_meta);
            }
        },
        |progress| {
            let payload = ProgressPayload {
                session_id: session_id.clone(),
                current_path: progress.current_path.clone(),
                files_checked: progress.files_checked,
                files_skipped: progress.files_skipped,
                status: "running".into(),
            };
            let _ = app.emit(events::SCAN_PROGRESS, &payload);
            let _ = app.emit(events::SCAN_FILE_CHECKED, &payload);
            if kind == "disk" {
                let _ = app.emit(events::DISK_PROGRESS, &payload);
            }
            if let Ok(db) = app.state::<AppState>().db.lock() {
                let _ = db.update_scan_progress(
                    &session_id,
                    progress.files_checked as i64,
                    progress.files_skipped as i64,
                );
            }
        },
    );

    let _ = flush_batch(&app, &session_id, &mut pending_files, &mut pending_meta);

    let mut status = "completed";
    let mut error_code: Option<String> = None;
    let mut error_message: Option<String> = None;
    match walk_result {
        Ok(summary) => {
            files_checked = summary.files_checked as i64;
            files_skipped = summary.files_skipped as i64;
            if summary.cancelled {
                status = "cancelled";
            } else if compute_duplicates {
                if let Err(err) = persist_duplicates(&app, &session_id, &candidates, &cancel) {
                    status = "failed";
                    error_code = Some(err.code);
                    error_message = Some(err.message);
                }
            }
            if status == "completed" || status == "cancelled" {
                if let Err(err) = persist_grouping(&app, &session_id) {
                    status = "failed";
                    error_code = Some(err.code);
                    error_message = Some(err.message);
                }
            }
            if kind == "custom" && (status == "completed" || status == "cancelled") {
                if let Err(err) = persist_threats(&app, &session_id) {
                    status = "failed";
                    error_code = Some(err.code);
                    error_message = Some(err.message);
                }
            }
        }
        Err(err) => {
            status = "failed";
            error_code = Some(err.code().to_string());
            error_message = Some(err.to_string());
        }
    }

    if let Ok(db) = app.state::<AppState>().db.lock() {
        let _ = db.finish_scan_session(
            &session_id,
            status,
            &utc_now(),
            files_checked,
            files_skipped,
            error_code.as_deref(),
            error_message.as_deref(),
        );
        if let Ok((total_bytes, allocated_bytes)) = db.session_size_totals(&session_id) {
            let summary = serde_json::json!({
                "root": root,
                "totalBytes": total_bytes,
                "allocatedBytes": allocated_bytes,
                "filesChecked": files_checked,
                "filesSkipped": files_skipped,
                "threatDetection": if kind == "custom" { "stored" } else { "notRun" },
            });
            let _ = db.put_scan_result(&session_id, "directory_summary", &summary.to_string());
        }
    }

    let payload = ProgressPayload {
        session_id: session_id.clone(),
        current_path: root,
        files_checked: files_checked as u64,
        files_skipped: files_skipped as u64,
        status: status.into(),
    };
    match status {
        "cancelled" => {
            let _ = app.emit(events::SCAN_CANCELLED, &payload);
        }
        "failed" => {
            let _ = app.emit(events::SCAN_ERROR, &payload);
        }
        _ => {
            let _ = app.emit(events::SCAN_COMPLETED, &payload);
            if kind == "disk" {
                let _ = app.emit(events::DISK_COMPLETED, &payload);
            }
        }
    }

    if let Ok(mut active) = app.state::<AppState>().active_task.lock() {
        if active
            .as_ref()
            .is_some_and(|task| task.session_id == session_id)
        {
            *active = None;
        }
    }
}

fn persist_grouping(app: &AppHandle, session_id: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let db = state.db.lock().map_err(poisoned)?;
    crate::file_intelligence::group_session(&db, session_id)?;
    Ok(())
}

fn persist_threats(app: &AppHandle, session_id: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let db = state.db.lock().map_err(poisoned)?;
    crate::threat_detection::analyze_session(&db, session_id)?;
    Ok(())
}

fn persist_duplicates(
    app: &AppHandle,
    session_id: &str,
    candidates: &[DuplicateCandidate],
    cancel: &AtomicBool,
) -> Result<(), AppError> {
    let groups = find_duplicates(candidates, cancel).map_err(path_error)?;
    let inserts = groups
        .into_iter()
        .map(|group| DuplicateGroupInsert {
            sha256: group.sha256,
            size_bytes: group.size_bytes as i64,
            hardlink_only: group.hardlink_only,
            wasted_bytes: group.wasted_bytes as i64,
            members: group
                .members
                .into_iter()
                .map(|member| (member.path, member.volume, member.index))
                .collect(),
        })
        .collect::<Vec<_>>();
    let state = app.state::<AppState>();
    let db = state.db.lock().map_err(poisoned)?;
    db.replace_duplicate_groups(session_id, &inserts)?;
    Ok(())
}

fn flush_batch(
    app: &AppHandle,
    session_id: &str,
    files: &mut Vec<DetectedFileInsert>,
    metadata: &mut Vec<FileMetadataInsert>,
) -> Result<(), AppError> {
    if files.is_empty() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let db = state.db.lock().map_err(poisoned)?;
    db.insert_walk_batch(session_id, files, metadata)?;
    files.clear();
    metadata.clear();
    Ok(())
}

fn path_error(err: ryvexel_paths::PathError) -> AppError {
    AppError::new(
        err.code(),
        "The selected directory could not be analyzed.",
        Some(err.to_string()),
    )
}

fn poisoned<T>(_: T) -> AppError {
    AppError::new("INTERNAL", "An internal lock is poisoned.", None)
}
