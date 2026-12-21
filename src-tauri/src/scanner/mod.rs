use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use ryvexel_db::{DetectedFileInsert, DuplicateGroupInsert, FileMetadataInsert};
use ryvexel_paths::{
    find_duplicates, validate_directory_root, walk_directory_controlled, DuplicateCandidate,
    FileIdentity, WalkCheckpoint, WalkOptions,
};
use serde::{Deserialize, Serialize};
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
        if db.paused_scan_session()?.is_some() {
            return Err(AppError::new(
                "SCAN_PAUSED",
                "A paused directory scan must be resumed or cancelled before another scan starts.",
                None,
            ));
        }
        db.get_settings()?.load_mode
    };
    let session_id = {
        let db = state.db.lock().map_err(poisoned)?;
        db.create_scan_session(kind, &load_mode, &utc_now())?
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.active_task.lock().map_err(poisoned)?;
        *active = Some(ActiveTask {
            session_id: session_id.clone(),
            cancel: Arc::clone(&cancel),
            pause: Arc::clone(&pause),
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
            vec![root_display],
            worker_kind,
            compute_duplicates,
            false,
            cancel,
            pause,
            None,
            Vec::new(),
            0,
            0,
        );
    });

    Ok(session_id)
}

pub fn start_profile_task(app: AppHandle, kind: &str) -> Result<String, AppError> {
    let profile = crate::scan_profiles::scan_profile(kind).map_err(|message| {
        AppError::new("INVALID_ARGUMENT", &message, None)
    })?;
    if profile.roots.is_empty() {
        return Err(AppError::new(
            "ROOTS_UNAVAILABLE",
            "No readable scan root exists for this profile on the current host.",
            None,
        ));
    }
    let roots = profile
        .roots
        .iter()
        .map(|root| root.path.clone())
        .collect::<Vec<_>>();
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
        if db.paused_scan_session()?.is_some() {
            return Err(AppError::new(
                "SCAN_PAUSED",
                "A paused directory scan must be resumed or cancelled before another scan starts.",
                None,
            ));
        }
        db.get_settings()?.load_mode
    };
    let session_id = {
        let db = state.db.lock().map_err(poisoned)?;
        db.create_scan_session(kind, &load_mode, &utc_now())?
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.active_task.lock().map_err(poisoned)?;
        *active = Some(ActiveTask {
            session_id: session_id.clone(),
            cancel: Arc::clone(&cancel),
            pause: Arc::clone(&pause),
        });
    }
    let started = ProgressPayload {
        session_id: session_id.clone(),
        current_path: roots[0].clone(),
        files_checked: 0,
        files_skipped: 0,
        status: "running".into(),
    };
    let _ = app.emit(events::SCAN_STARTED, &started);
    let worker_app = app.clone();
    let worker_session = session_id.clone();
    let worker_kind = kind.to_string();
    std::thread::spawn(move || {
        run_walk(
            worker_app,
            worker_session,
            roots,
            worker_kind,
            false,
            true,
            cancel,
            pause,
            None,
            Vec::new(),
            0,
            0,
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
        None => {
            drop(active);
            let db = state.db.lock().map_err(poisoned)?;
            let session = db
                .get_scan_session(session_id)?
                .ok_or_else(|| AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None))?;
            if session.status != "paused" {
                return Err(AppError::new(
                    "INVALID_ARGUMENT",
                    "No directory task is running.",
                    None,
                ));
            }
            db.finish_scan_session(
                session_id,
                "cancelled",
                &utc_now(),
                session.files_checked,
                session.files_skipped,
                None,
                None,
            )?;
            Ok(())
        }
    }
}

pub fn pause_task(state: &AppState, session_id: &str) -> Result<(), AppError> {
    let active = state.active_task.lock().map_err(poisoned)?;
    match active.as_ref() {
        Some(task) if task.session_id == session_id => {
            task.pause.store(true, Ordering::Relaxed);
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

pub fn resume_directory_task(app: AppHandle, session_id: &str) -> Result<(), AppError> {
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
    let checkpoint = {
        let db = state.db.lock().map_err(poisoned)?;
        let session = db.get_scan_session(session_id)?.ok_or_else(|| {
            AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None)
        })?;
        if session.status != "paused" {
            return Err(AppError::new(
                "INVALID_ARGUMENT",
                "Only a paused directory scan can be resumed.",
                None,
            ));
        }
        let raw = db.scan_checkpoint(session_id)?.ok_or_else(|| {
            AppError::new(
                "CHECKPOINT_MISSING",
                "The paused scan has no saved checkpoint.",
                None,
            )
        })?;
        let checkpoint: ScanCheckpoint = serde_json::from_str(&raw).map_err(|err| {
            AppError::new(
                "CHECKPOINT_INVALID",
                "The saved scan checkpoint could not be read.",
                Some(err.to_string()),
            )
        })?;
        db.mark_scan_running(session_id)?;
        checkpoint
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.active_task.lock().map_err(poisoned)?;
        *active = Some(ActiveTask {
            session_id: session_id.to_string(),
            cancel: Arc::clone(&cancel),
            pause: Arc::clone(&pause),
        });
    }
    let resumed = ProgressPayload {
        session_id: session_id.to_string(),
        current_path: checkpoint.root.clone(),
        files_checked: checkpoint.walk.files_checked,
        files_skipped: checkpoint.walk.files_skipped,
        status: "running".into(),
    };
    let _ = app.emit(events::SCAN_RESUMED, &resumed);

    let worker_app = app.clone();
    let worker_session = session_id.to_string();
    std::thread::spawn(move || {
        let mut roots = vec![checkpoint.root.clone()];
        roots.extend(checkpoint.remaining_roots.clone());
        run_walk(
            worker_app,
            worker_session,
            roots,
            checkpoint.kind.clone(),
            checkpoint.compute_duplicates,
            checkpoint.skip_pseudo_filesystems,
            cancel,
            pause,
            Some(checkpoint.walk.clone()),
            checkpoint.candidates.iter().map(stored_candidate).collect(),
            checkpoint.walk.files_checked as i64,
            checkpoint.walk.files_skipped as i64,
        );
    });
    Ok(())
}

fn run_walk(
    app: AppHandle,
    session_id: String,
    roots: Vec<String>,
    kind: String,
    compute_duplicates: bool,
    skip_pseudo_filesystems: bool,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    mut resume: Option<WalkCheckpoint>,
    mut candidates: Vec<DuplicateCandidate>,
    mut files_checked: i64,
    mut files_skipped: i64,
) {
    let mut pending_files = Vec::new();
    let mut pending_meta = Vec::new();
    let mut status = "completed";
    let mut error_code: Option<String> = None;
    let mut error_message: Option<String> = None;
    let mut paused_checkpoint: Option<ScanCheckpoint> = None;
    let mut root = roots.first().cloned().unwrap_or_default();

    for (index, current_root) in roots.iter().enumerate() {
        root = current_root.clone();
        let start_checked = resume
            .as_ref()
            .map(|checkpoint| checkpoint.files_checked as i64)
            .unwrap_or(0);
        let start_skipped = resume
            .as_ref()
            .map(|checkpoint| checkpoint.files_skipped as i64)
            .unwrap_or(0);
        let base_checked = files_checked;
        let base_skipped = files_skipped;
        let walk_result = walk_directory_controlled(
            current_root,
            &WalkOptions {
                max_depth: None,
                progress_interval: Duration::from_millis(250),
                skip_pseudo_filesystems,
            },
            &cancel,
            &pause,
            resume.take(),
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
                let checked = base_checked + progress.files_checked as i64 - start_checked;
                let skipped = base_skipped + progress.files_skipped as i64 - start_skipped;
                let payload = ProgressPayload {
                    session_id: session_id.clone(),
                    current_path: progress.current_path.clone(),
                    files_checked: checked.max(0) as u64,
                    files_skipped: skipped.max(0) as u64,
                    status: "running".into(),
                };
                let _ = app.emit(events::SCAN_PROGRESS, &payload);
                let _ = app.emit(events::SCAN_FILE_CHECKED, &payload);
                if kind == "disk" {
                    let _ = app.emit(events::DISK_PROGRESS, &payload);
                }
                if let Ok(db) = app.state::<AppState>().db.lock() {
                    let _ = db.update_scan_progress(&session_id, checked.max(0), skipped.max(0));
                }
            },
        );
        let _ = flush_batch(&app, &session_id, &mut pending_files, &mut pending_meta);

        match walk_result {
            Ok(summary) => {
                files_checked = base_checked + summary.files_checked as i64 - start_checked;
                files_skipped = base_skipped + summary.files_skipped as i64 - start_skipped;
                if summary.cancelled {
                    status = "cancelled";
                    break;
                }
                if summary.paused {
                    status = "paused";
                    let mut walk = summary.checkpoint.clone().unwrap_or(WalkCheckpoint {
                        stack: Vec::new(),
                        visited_dirs: Vec::new(),
                        pending_dir: None,
                        files_checked: summary.files_checked,
                        files_skipped: summary.files_skipped,
                        directories_seen: summary.directories_seen,
                    });
                    walk.files_checked = files_checked.max(0) as u64;
                    walk.files_skipped = files_skipped.max(0) as u64;
                    paused_checkpoint = Some(ScanCheckpoint {
                        root: current_root.clone(),
                        remaining_roots: roots[index + 1..].to_vec(),
                        kind: kind.clone(),
                        compute_duplicates,
                        skip_pseudo_filesystems,
                        walk,
                        candidates: candidates.iter().map(StoredCandidate::from_candidate).collect(),
                    });
                    break;
                }
            }
            Err(err) => {
                status = "failed";
                error_code = Some(err.code().to_string());
                error_message = Some(err.to_string());
                break;
            }
        }
    }

    if status == "paused" {
        if let Some(checkpoint) = paused_checkpoint {
            match serde_json::to_string(&checkpoint) {
                Ok(raw) => {
                    if let Ok(db) = app.state::<AppState>().db.lock() {
                        if db
                            .save_paused_checkpoint(
                                &session_id,
                                &raw,
                                files_checked,
                                files_skipped,
                            )
                            .is_err()
                        {
                            status = "failed";
                            error_code = Some("CHECKPOINT_SAVE_FAILED".into());
                            error_message = Some(
                                "The scan paused, but the checkpoint could not be saved.".into(),
                            );
                        }
                    } else {
                        status = "failed";
                        error_code = Some("INTERNAL".into());
                        error_message = Some("The database lock is poisoned.".into());
                    }
                }
                Err(err) => {
                    status = "failed";
                    error_code = Some("CHECKPOINT_SAVE_FAILED".into());
                    error_message = Some(err.to_string());
                }
            }
        } else {
            status = "failed";
            error_code = Some("CHECKPOINT_SAVE_FAILED".into());
            error_message = Some("The scan paused, but no checkpoint was produced.".into());
        }
    } else if status == "completed" || status == "cancelled" {
        if compute_duplicates {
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
        if matches!(kind.as_str(), "custom" | "quick" | "full")
            && (status == "completed" || status == "cancelled")
        {
            if let Err(err) = persist_threats(&app, &session_id) {
                status = "failed";
                error_code = Some(err.code);
                error_message = Some(err.message);
            }
        }
    }

    if let Ok(db) = app.state::<AppState>().db.lock() {
        if status != "paused" {
            let _ = db.finish_scan_session(
                &session_id,
                status,
                &utc_now(),
                files_checked,
                files_skipped,
                error_code.as_deref(),
                error_message.as_deref(),
            );
        }
        if let Ok((total_bytes, allocated_bytes)) = db.session_size_totals(&session_id) {
            let summary = serde_json::json!({
                "root": root,
                "roots": roots,
                "totalBytes": total_bytes,
                "allocatedBytes": allocated_bytes,
                "filesChecked": files_checked,
                "filesSkipped": files_skipped,
                "threatDetection": if matches!(kind.as_str(), "custom" | "quick" | "full") { "stored" } else { "notRun" },
            });
            let _ = db.put_scan_result(&session_id, "directory_summary", &summary.to_string());
        }
    }

    let payload = ProgressPayload {
        session_id: session_id.clone(),
        current_path: root,
        files_checked: files_checked.max(0) as u64,
        files_skipped: files_skipped.max(0) as u64,
        status: status.into(),
    };
    match status {
        "paused" => {
            let _ = app.emit(events::SCAN_PAUSED, &payload);
        }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScanCheckpoint {
    root: String,
    #[serde(default)]
    remaining_roots: Vec<String>,
    kind: String,
    compute_duplicates: bool,
    #[serde(default)]
    skip_pseudo_filesystems: bool,
    walk: WalkCheckpoint,
    candidates: Vec<StoredCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredCandidate {
    path: String,
    size_bytes: u64,
    volume: Option<String>,
    index: Option<String>,
}

impl StoredCandidate {
    fn from_candidate(candidate: &DuplicateCandidate) -> Self {
        Self {
            path: candidate.path.clone(),
            size_bytes: candidate.size_bytes,
            volume: candidate
                .identity
                .as_ref()
                .map(|identity| identity.volume.clone()),
            index: candidate
                .identity
                .as_ref()
                .map(|identity| identity.index.clone()),
        }
    }
}

fn stored_candidate(candidate: &StoredCandidate) -> DuplicateCandidate {
    DuplicateCandidate {
        path: candidate.path.clone(),
        size_bytes: candidate.size_bytes,
        identity: match (&candidate.volume, &candidate.index) {
            (Some(volume), Some(index)) => Some(FileIdentity {
                volume: volume.clone(),
                index: index.clone(),
            }),
            _ => None,
        },
    }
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
