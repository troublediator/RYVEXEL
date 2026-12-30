use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

use ryvexel_db::{Database, DetectedFileInsert, DuplicateGroupInsert, FileMetadataInsert};
use ryvexel_paths::{
    find_duplicates, path_is_within, reject_symlink_components, validate_directory_root,
    walk_directory_controlled, DuplicateCandidate, FileIdentity, WalkCheckpoint, WalkOptions,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::events;
use crate::state::{ActiveTask, AppState};

const BATCH: usize = 256;

/// Where a scan keeps its state and sends its events.
pub trait ScanHost: Clone + Send + 'static {
    fn state(&self) -> &AppState;
    fn emit(&self, event: &str, payload: &ProgressPayload);
}

impl ScanHost for AppHandle {
    fn state(&self) -> &AppState {
        Manager::state::<AppState>(self).inner()
    }

    fn emit(&self, event: &str, payload: &ProgressPayload) {
        let _ = Emitter::emit(self, event, payload);
    }
}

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

/// True when a stored path is inside one of the roots and no link is on the way.
pub fn path_in_scope(path: &str, roots: &[String]) -> bool {
    let path = Path::new(path);
    roots
        .iter()
        .any(|root| path_is_within(path, Path::new(root)))
        && reject_symlink_components(path).is_ok()
}

struct Job {
    session_id: String,
    roots: Vec<String>,
    scope: Vec<String>,
    kind: String,
    compute_duplicates: bool,
    skip_pseudo_filesystems: bool,
    throttle: Duration,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    finalizing: Arc<AtomicBool>,
    resume: Option<WalkCheckpoint>,
    candidates: Vec<DuplicateCandidate>,
    files_checked: i64,
    files_skipped: i64,
}

/// Pause inserted after each stored batch.
fn throttle_for(load_mode: &str) -> Duration {
    match load_mode {
        "low" => Duration::from_millis(40),
        "balanced" => Duration::from_millis(5),
        _ => Duration::ZERO,
    }
}

fn idle_slot(state: &AppState) -> Result<MutexGuard<'_, Option<ActiveTask>>, AppError> {
    let active = state.active_task.lock().map_err(poisoned)?;
    if active.is_some() {
        return Err(AppError::new(
            "TASK_ALREADY_RUNNING",
            "Another directory task is already running.",
            None,
        ));
    }
    Ok(active)
}

fn claim(active: &mut Option<ActiveTask>, session_id: &str) -> Job {
    let job = Job {
        session_id: session_id.to_string(),
        roots: Vec::new(),
        scope: Vec::new(),
        kind: String::new(),
        compute_duplicates: false,
        skip_pseudo_filesystems: false,
        throttle: Duration::ZERO,
        cancel: Arc::new(AtomicBool::new(false)),
        pause: Arc::new(AtomicBool::new(false)),
        finalizing: Arc::new(AtomicBool::new(false)),
        resume: None,
        candidates: Vec::new(),
        files_checked: 0,
        files_skipped: 0,
    };
    *active = Some(ActiveTask {
        session_id: session_id.to_string(),
        cancel: Arc::clone(&job.cancel),
        pause: Arc::clone(&job.pause),
        finalizing: Arc::clone(&job.finalizing),
    });
    job
}

fn release(state: &AppState, session_id: &str) {
    let mut active = state
        .active_task
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if active
        .as_ref()
        .is_some_and(|task| task.session_id == session_id)
    {
        *active = None;
    }
}

fn progress_payload(job: &Job, status: &str) -> ProgressPayload {
    ProgressPayload {
        session_id: job.session_id.clone(),
        current_path: job.roots.first().cloned().unwrap_or_default(),
        files_checked: job.files_checked.max(0) as u64,
        files_skipped: job.files_skipped.max(0) as u64,
        status: status.into(),
    }
}

pub fn start_directory_task<H: ScanHost>(
    host: H,
    kind: &str,
    root: &str,
    compute_duplicates: bool,
) -> Result<String, AppError> {
    let root = validate_directory_root(root).map_err(path_error)?;
    // One spelling per root, so stored paths do not mix separators.
    #[cfg(windows)]
    let root: std::path::PathBuf = root.components().collect();
    let job = prepare_start(
        host.state(),
        kind,
        vec![root.display().to_string()],
        compute_duplicates,
        false,
    )?;
    launch(host, job)
}

pub fn start_profile_task<H: ScanHost>(host: H, kind: &str) -> Result<String, AppError> {
    let profile = crate::scan_profiles::scan_profile(kind)
        .map_err(|message| AppError::new("INVALID_ARGUMENT", &message, None))?;
    if profile.roots.is_empty() {
        return Err(AppError::new(
            "ROOTS_UNAVAILABLE",
            "No readable scan root exists for this profile on the current host.",
            None,
        ));
    }
    let roots = profile.roots.into_iter().map(|root| root.path).collect();
    let job = prepare_start(host.state(), kind, roots, false, true)?;
    launch(host, job)
}

/// Check, create and claim under one lock so two starts cannot both succeed.
fn prepare_start(
    state: &AppState,
    kind: &str,
    roots: Vec<String>,
    compute_duplicates: bool,
    skip_pseudo_filesystems: bool,
) -> Result<Job, AppError> {
    let mut active = idle_slot(state)?;
    let db = state.db.lock().map_err(poisoned)?;
    if db.paused_scan_session()?.is_some() {
        return Err(AppError::new(
            "SCAN_PAUSED",
            "A paused directory scan must be resumed or cancelled before another scan starts.",
            None,
        ));
    }
    let load_mode = db.get_settings()?.load_mode;
    let session_id = db.create_scan_session(kind, &load_mode, &utc_now())?;
    let mut job = claim(&mut active, &session_id);
    job.scope = roots.clone();
    job.roots = roots;
    job.kind = kind.to_string();
    job.compute_duplicates = compute_duplicates;
    job.skip_pseudo_filesystems = skip_pseudo_filesystems;
    job.throttle = throttle_for(&load_mode);
    Ok(job)
}

fn launch<H: ScanHost>(host: H, job: Job) -> Result<String, AppError> {
    let started = progress_payload(&job, "running");
    host.emit(events::SCAN_STARTED, &started);
    if job.kind == "disk" {
        host.emit(events::DISK_PROGRESS, &started);
    }
    let session_id = job.session_id.clone();
    spawn(host, job)?;
    Ok(session_id)
}

fn spawn<H: ScanHost>(host: H, job: Job) -> Result<(), AppError> {
    let session_id = job.session_id.clone();
    let worker = host.clone();
    let spawned = std::thread::Builder::new()
        .name("ryvexel-scan".into())
        .spawn(move || {
            let session_id = job.session_id.clone();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_walk(&worker, job)
            }));
            if outcome.is_err() {
                abandon(&worker, &session_id, "The scan worker stopped unexpectedly.");
            }
        });
    if let Err(err) = spawned {
        abandon(&host, &session_id, "The scan worker could not be started.");
        return Err(AppError::new(
            "INTERNAL",
            "The scan worker could not be started.",
            Some(err.to_string()),
        ));
    }
    Ok(())
}

fn abandon<H: ScanHost>(host: &H, session_id: &str, message: &str) {
    let state = host.state();
    let (checked, skipped) = {
        let db = state.db.lock().unwrap_or_else(|poison| poison.into_inner());
        let counts = db
            .get_scan_session(session_id)
            .ok()
            .flatten()
            .map(|session| (session.files_checked, session.files_skipped))
            .unwrap_or((0, 0));
        let _ = db.finish_scan_session(
            session_id,
            "failed",
            &utc_now(),
            counts.0,
            counts.1,
            Some("INTERNAL"),
            Some(message),
        );
        counts
    };
    release(state, session_id);
    host.emit(
        events::SCAN_ERROR,
        &ProgressPayload {
            session_id: session_id.to_string(),
            current_path: String::new(),
            files_checked: checked.max(0) as u64,
            files_skipped: skipped.max(0) as u64,
            status: "failed".into(),
        },
    );
}

pub fn cancel_task(state: &AppState, session_id: &str) -> Result<(), AppError> {
    let active = state.active_task.lock().map_err(poisoned)?;
    match active.as_ref() {
        Some(task) if task.session_id == session_id => {
            task.cancel.store(true, Ordering::SeqCst);
            Ok(())
        }
        Some(_) => Err(AppError::new(
            "INVALID_ARGUMENT",
            "The requested session is not the running task.",
            None,
        )),
        None => {
            let db = state.db.lock().map_err(poisoned)?;
            let session = db.get_scan_session(session_id)?.ok_or_else(|| {
                AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None)
            })?;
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
            if task.finalizing.load(Ordering::SeqCst) {
                return Err(AppError::new(
                    "PAUSE_UNAVAILABLE",
                    "The directory walk has finished and results are being analyzed. This stage can only be cancelled.",
                    None,
                ));
            }
            task.pause.store(true, Ordering::SeqCst);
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

pub fn resume_directory_task<H: ScanHost>(host: H, session_id: &str) -> Result<(), AppError> {
    let job = prepare_resume(host.state(), session_id)?;
    host.emit(events::SCAN_RESUMED, &progress_payload(&job, "running"));
    spawn(host, job)
}

fn invalid_checkpoint(detail: &str) -> AppError {
    AppError::new(
        "CHECKPOINT_INVALID",
        "The saved scan checkpoint could not be read.",
        Some(detail.to_string()),
    )
}

fn prepare_resume(state: &AppState, session_id: &str) -> Result<Job, AppError> {
    let mut active = idle_slot(state)?;
    let db = state.db.lock().map_err(poisoned)?;
    let session = db
        .get_scan_session(session_id)?
        .ok_or_else(|| AppError::new("INVALID_ARGUMENT", "Scan session was not found.", None))?;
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
    let checkpoint: ScanCheckpoint =
        serde_json::from_str(&raw).map_err(|err| invalid_checkpoint(&err.to_string()))?;
    if checkpoint.kind != session.kind {
        return Err(invalid_checkpoint("checkpoint kind does not match the session"));
    }
    let mut roots = vec![checkpoint.root.clone()];
    roots.extend(checkpoint.remaining_roots.iter().cloned());
    if !checkpoint.skip_pseudo_filesystems
        && (roots.len() > 1 || checkpoint.scope.iter().any(|root| root != &checkpoint.root))
    {
        return Err(invalid_checkpoint("a directory scan has exactly one root"));
    }
    let scope = if checkpoint.scope.is_empty() {
        roots.clone()
    } else {
        checkpoint.scope.clone()
    };
    if roots.iter().any(|root| !scope.contains(root)) {
        return Err(invalid_checkpoint("checkpoint root is outside the scan scope"));
    }
    // Fail here, while the session is still paused, if the root is gone.
    validate_directory_root(&checkpoint.root).map_err(path_error)?;
    db.mark_scan_running(session_id)?;

    let mut job = claim(&mut active, session_id);
    job.roots = roots;
    job.scope = scope;
    job.kind = checkpoint.kind;
    job.compute_duplicates = checkpoint.compute_duplicates;
    job.skip_pseudo_filesystems = checkpoint.skip_pseudo_filesystems;
    job.throttle = throttle_for(&session.load_mode);
    job.candidates = checkpoint.candidates.iter().map(stored_candidate).collect();
    job.files_checked = checkpoint.walk.files_checked as i64;
    job.files_skipped = checkpoint.walk.files_skipped as i64;
    job.resume = Some(checkpoint.walk);
    Ok(job)
}

fn with_db<T>(
    state: &AppState,
    work: impl FnOnce(&Database) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let db = state.db.lock().map_err(poisoned)?;
    work(&db)
}

fn run_walk<H: ScanHost>(host: &H, job: Job) {
    let Job {
        session_id,
        roots,
        scope,
        kind,
        compute_duplicates,
        skip_pseudo_filesystems,
        throttle,
        cancel,
        pause,
        finalizing,
        mut resume,
        mut candidates,
        mut files_checked,
        mut files_skipped,
    } = job;
    let state = host.state();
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
        let mut store_error: Option<AppError> = None;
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
                    if compute_duplicates {
                        candidates.push(DuplicateCandidate {
                            path: item.metadata.path.clone(),
                            size_bytes: item.metadata.size_bytes,
                            identity: item.metadata.identity.clone(),
                        });
                    }
                }
                let meta = item.metadata;
                let size_bytes = meta.size_bytes.min(i64::MAX as u64) as i64;
                let allocated_bytes = meta.allocated_bytes.map(|value| value as i64);
                let analysis_status = if skipped { "skipped" } else { "metadata" };
                pending_files.push(DetectedFileInsert {
                    path: meta.path.clone(),
                    size_bytes,
                    allocated_bytes,
                    sha256: None,
                    skip_reason: item.skip_reason,
                    analysis_status: analysis_status.into(),
                });
                let file_type = if meta.is_symlink {
                    "symlink"
                } else if meta.is_dir {
                    "directory"
                } else {
                    "file"
                };
                let (volume_serial, file_index) = match meta.identity {
                    Some(identity) => (Some(identity.volume), Some(identity.index)),
                    None => (None, None),
                };
                pending_meta.push(FileMetadataInsert {
                    path: meta.path,
                    name: meta.name,
                    extension: meta.extension,
                    size_bytes,
                    allocated_bytes,
                    created_at_fs: meta.created_at_fs,
                    modified_at_fs: meta.modified_at_fs,
                    accessed_at_fs: meta.accessed_at_fs,
                    sha256: None,
                    volume_serial,
                    file_index,
                    hardlink_count: meta.hardlink_count.map(|value| value as i64),
                    file_type: file_type.into(),
                    analysis_status: analysis_status.into(),
                });
                if pending_files.len() >= BATCH && store_error.is_none() {
                    match flush_batch(state, &session_id, &mut pending_files, &mut pending_meta) {
                        Ok(()) if !throttle.is_zero() => std::thread::sleep(throttle),
                        Ok(()) => {}
                        Err(err) => {
                            store_error = Some(err);
                            cancel.store(true, Ordering::SeqCst);
                        }
                    }
                }
            },
            |progress| {
                let checked = (base_checked + progress.files_checked as i64 - start_checked).max(0);
                let skipped = (base_skipped + progress.files_skipped as i64 - start_skipped).max(0);
                let payload = ProgressPayload {
                    session_id: session_id.clone(),
                    current_path: progress.current_path.clone(),
                    files_checked: checked as u64,
                    files_skipped: skipped as u64,
                    status: "running".into(),
                };
                host.emit(events::SCAN_PROGRESS, &payload);
                host.emit(events::SCAN_FILE_CHECKED, &payload);
                if kind == "disk" {
                    host.emit(events::DISK_PROGRESS, &payload);
                }
                let _ = with_db(state, |db| {
                    Ok(db.update_scan_progress(&session_id, checked, skipped)?)
                });
            },
        );
        if store_error.is_none() {
            store_error =
                flush_batch(state, &session_id, &mut pending_files, &mut pending_meta).err();
        }
        if let Some(err) = store_error {
            status = "failed";
            error_code = Some(err.code);
            error_message = Some(err.message);
            break;
        }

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
                    if let Some(mut walk) = summary.checkpoint {
                        walk.files_checked = files_checked.max(0) as u64;
                        walk.files_skipped = files_skipped.max(0) as u64;
                        paused_checkpoint = Some(ScanCheckpoint {
                            root: current_root.clone(),
                            remaining_roots: roots[index + 1..].to_vec(),
                            scope: scope.clone(),
                            kind: kind.clone(),
                            compute_duplicates,
                            skip_pseudo_filesystems,
                            walk,
                            candidates: candidates
                                .iter()
                                .map(StoredCandidate::from_candidate)
                                .collect(),
                        });
                    }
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

    let detects = matches!(kind.as_str(), "custom" | "quick" | "full");
    let mut analyzed = false;
    if status == "paused" {
        let saved = match paused_checkpoint {
            Some(checkpoint) => serde_json::to_string(&checkpoint)
                .map_err(|err| err.to_string())
                .and_then(|raw| {
                    // Hold the slot lock so a cancel accepted earlier is honored here.
                    let mut slot = state.active_task.lock().map_err(|_| "lock poisoned".to_string())?;
                    if cancel.load(Ordering::SeqCst) {
                        return Ok(false);
                    }
                    with_db(state, |db| {
                        Ok(db.save_paused_checkpoint(&session_id, &raw, files_checked, files_skipped)?)
                    })
                    .map(|()| {
                        // Later cancels now reach the stored paused session.
                        *slot = None;
                        true
                    })
                    .map_err(|_| "The scan paused, but the checkpoint could not be saved.".into())
                }),
            None => Err("The scan paused, but no checkpoint was produced.".into()),
        };
        match saved {
            Ok(true) => {}
            Ok(false) => status = "cancelled",
            Err(message) => {
                status = "failed";
                error_code = Some("CHECKPOINT_SAVE_FAILED".into());
                error_message = Some(message);
            }
        }
    } else if status == "completed" {
        finalizing.store(true, Ordering::SeqCst);
        let access = |work: &mut dyn FnMut(&Database) -> Result<(), AppError>| {
            with_db(state, |db| work(db))
        };
        let outcome = (|| -> Result<(), AppError> {
            if compute_duplicates {
                candidates.retain(|candidate| {
                    !cancel.load(Ordering::Relaxed) && path_in_scope(&candidate.path, &scope)
                });
                persist_duplicates(state, &session_id, &candidates, &cancel)?;
            }
            if cancel.load(Ordering::SeqCst) {
                return Ok(());
            }
            crate::file_intelligence::group_session_scoped(&access, &session_id, Some(&scope), &cancel)?;
            if detects {
                analyzed = crate::threat_detection::analyze_session_throttled(
                    &access,
                    &session_id,
                    Some(&scope),
                    &cancel,
                    throttle,
                )?
                .is_some();
            }
            Ok(())
        })();
        match outcome {
            Err(err) => {
                status = "failed";
                error_code = Some(err.code);
                error_message = Some(err.message);
            }
            Ok(()) if cancel.load(Ordering::SeqCst) => status = "cancelled",
            Ok(()) => {}
        }
    }

    let _ = with_db(state, |db| {
        if let Ok((total_bytes, allocated_bytes)) = db.session_size_totals(&session_id) {
            let summary = serde_json::json!({
                "root": root,
                "roots": scope,
                "totalBytes": total_bytes,
                "allocatedBytes": allocated_bytes,
                "filesChecked": files_checked,
                "filesSkipped": files_skipped,
                "threatDetection": if analyzed { "stored" } else { "notRun" },
            });
            let _ = db.put_scan_result(&session_id, "directory_summary", &summary.to_string());
        }
        if status != "paused" {
            db.finish_scan_session(
                &session_id,
                status,
                &utc_now(),
                files_checked,
                files_skipped,
                error_code.as_deref(),
                error_message.as_deref(),
            )?;
        }
        Ok(())
    });

    // Free the slot before announcing the end, so the next start is accepted.
    release(state, &session_id);
    let payload = ProgressPayload {
        session_id,
        current_path: root,
        files_checked: files_checked.max(0) as u64,
        files_skipped: files_skipped.max(0) as u64,
        status: status.into(),
    };
    match status {
        "paused" => host.emit(events::SCAN_PAUSED, &payload),
        "cancelled" => host.emit(events::SCAN_CANCELLED, &payload),
        "failed" => host.emit(events::SCAN_ERROR, &payload),
        _ => {
            host.emit(events::SCAN_COMPLETED, &payload);
            if kind == "disk" {
                host.emit(events::DISK_COMPLETED, &payload);
            }
        }
    }
}

fn persist_duplicates(
    state: &AppState,
    session_id: &str,
    candidates: &[DuplicateCandidate],
    cancel: &AtomicBool,
) -> Result<(), AppError> {
    let groups = find_duplicates(candidates, cancel).map_err(path_error)?;
    if cancel.load(Ordering::SeqCst) {
        return Ok(());
    }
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
    with_db(state, |db| Ok(db.replace_duplicate_groups(session_id, &inserts)?))
}

fn flush_batch(
    state: &AppState,
    session_id: &str,
    files: &mut Vec<DetectedFileInsert>,
    metadata: &mut Vec<FileMetadataInsert>,
) -> Result<(), AppError> {
    if files.is_empty() {
        return Ok(());
    }
    with_db(state, |db| Ok(db.insert_walk_batch(session_id, files, metadata)?))?;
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
    #[serde(default)]
    scope: Vec<String>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Mutex;
    use tempfile::tempdir;

    #[derive(Clone)]
    struct TestHost {
        state: Arc<AppState>,
        /// (event, slot was free when emitted)
        events: Arc<Mutex<Vec<(String, bool)>>>,
        panic_on_progress: bool,
    }

    impl ScanHost for TestHost {
        fn state(&self) -> &AppState {
            &self.state
        }
        fn emit(&self, event: &str, _: &ProgressPayload) {
            if self.panic_on_progress && event == events::SCAN_PROGRESS {
                panic!("synthetic worker failure");
            }
            let free = self.state.active_task.lock().unwrap().is_none();
            self.events.lock().unwrap().push((event.into(), free));
        }
    }

    fn host() -> TestHost {
        let (db, open_outcome) = (
            Database::open_in_memory().unwrap(),
            ryvexel_db::OpenOutcome { recovered_empty: false, quarantined_path: None },
        );
        TestHost {
            state: Arc::new(AppState {
                db: Mutex::new(db),
                open_outcome,
                database_path: String::new(),
                active_task: Mutex::new(None),
            }),
            events: Arc::default(),
            panic_on_progress: false,
        }
    }

    fn fixture(count: usize) -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        for index in 0..count {
            fs::write(dir.path().join(format!("f{index}.txt")), b"same").unwrap();
        }
        dir
    }

    fn root(dir: &tempfile::TempDir) -> String {
        dir.path().to_str().unwrap().to_string()
    }

    fn session(host: &TestHost, id: &str) -> ryvexel_db::ScanSessionRecord {
        host.state.db.lock().unwrap().get_scan_session(id).unwrap().unwrap()
    }

    fn wait_for(host: &TestHost, event: &str) {
        for _ in 0..1000 {
            if host.events.lock().unwrap().iter().any(|(name, _)| name == event) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("event {event} was not emitted");
    }

    fn paused(host: &TestHost, roots: Vec<String>, profile: bool) -> String {
        let kind = if profile { "quick" } else { "custom" };
        let job = prepare_start(&host.state, kind, roots, false, profile).unwrap();
        let id = job.session_id.clone();
        pause_task(&host.state, &id).unwrap();
        run_walk(host, job);
        assert_eq!(session(host, &id).status, "paused");
        id
    }

    #[test]
    fn completed_scan_analyzes_only_its_root_and_frees_the_slot_first() {
        let outer = tempdir().unwrap();
        let inner = outer.path().join("inner");
        fs::create_dir(&inner).unwrap();
        fs::write(inner.join("in.txt"), b"in").unwrap();
        fs::write(outer.path().join("out.txt"), b"out").unwrap();
        let host = host();
        let id = start_directory_task(host.clone(), "custom", inner.to_str().unwrap(), false).unwrap();
        wait_for(&host, events::SCAN_COMPLETED);
        assert_eq!(session(&host, &id).status, "completed");
        let db = host.state.db.lock().unwrap();
        let files = db.list_detected_files(&id, 10, 0).unwrap();
        assert_eq!(files.len(), 1);
        assert!(files[0].path.ends_with("in.txt") && files[0].sha256.is_some());
        assert!(host.events.lock().unwrap().contains(&(events::SCAN_COMPLETED.into(), true)));
    }

    #[test]
    fn concurrent_starts_admit_exactly_one() {
        let host = host();
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let state = Arc::clone(&host.state);
                std::thread::spawn(move || {
                    prepare_start(&state, "custom", vec!["x".into()], false, false).is_ok()
                })
            })
            .collect();
        let admitted = handles.into_iter().map(|h| h.join().unwrap());
        assert_eq!(admitted.filter(|ok| *ok).count(), 1);
        assert_eq!(host.state.db.lock().unwrap().scan_session_count().unwrap(), 1);
    }

    #[test]
    fn pause_resume_across_roots_keeps_totals_and_scope() {
        let (a, b) = (fixture(3), fixture(4));
        let host = host();
        let id = paused(&host, vec![root(&a), root(&b)], true);
        let err = prepare_start(&host.state, "custom", vec![root(&a)], false, false).err().unwrap();
        assert_eq!(err.code, "SCAN_PAUSED");
        let job = prepare_resume(&host.state, &id).unwrap();
        assert_eq!(job.scope.len(), 2);
        run_walk(&host, job);
        let done = session(&host, &id);
        assert_eq!((done.status.as_str(), done.files_checked), ("completed", 7));
    }

    #[test]
    fn cancelling_a_paused_scan_unblocks_new_scans() {
        let dir = fixture(1);
        let host = host();
        let id = paused(&host, vec![root(&dir)], false);
        cancel_task(&host.state, &id).unwrap();
        assert_eq!(session(&host, &id).status, "cancelled");
        assert!(prepare_start(&host.state, "custom", vec![root(&dir)], false, false).is_ok());
    }

    #[test]
    fn cancel_wins_over_pause_and_skips_analysis() {
        let dir = fixture(2);
        let host = host();
        let job = prepare_start(&host.state, "custom", vec![root(&dir)], false, false).unwrap();
        let id = job.session_id.clone();
        pause_task(&host.state, &id).unwrap();
        cancel_task(&host.state, &id).unwrap();
        run_walk(&host, job);
        assert_eq!(session(&host, &id).status, "cancelled");
        let db = host.state.db.lock().unwrap();
        assert!(crate::threat_detection::load_snapshot(&db, &id).unwrap().is_none());
    }

    #[test]
    fn analysis_honors_cancel_and_scope_and_refuses_pause() {
        let dir = fixture(2);
        let other = fixture(0);
        let host = host();
        let job = prepare_start(&host.state, "custom", vec![root(&dir)], false, false).unwrap();
        let id = job.session_id.clone();
        job.finalizing.store(true, Ordering::SeqCst);
        assert_eq!(pause_task(&host.state, &id).unwrap_err().code, "PAUSE_UNAVAILABLE");
        run_walk(&host, job);
        let db = host.state.db.lock().unwrap();
        let access = |work: &mut dyn FnMut(&Database) -> Result<(), AppError>| work(&db);
        let cancelled = crate::threat_detection::analyze_session_scoped(
            &access, &id, Some(&[root(&dir)]), &AtomicBool::new(true),
        );
        assert!(cancelled.unwrap().is_none());
        let grouping = crate::file_intelligence::group_session_scoped(
            &access, &id, Some(&[root(&dir)]), &AtomicBool::new(true),
        );
        assert!(grouping.unwrap().is_none());
        let scoped = crate::threat_detection::analyze_session_scoped(
            &access, &id, Some(&[root(&other)]), &AtomicBool::new(false),
        )
        .unwrap()
        .unwrap();
        assert_eq!((scoped.files_analyzed, scoped.files_skipped), (0, 2));
    }

    #[test]
    fn bad_checkpoints_leave_the_session_paused() {
        let (dir, other) = (fixture(1), fixture(1));
        let host = host();
        let id = paused(&host, vec![root(&dir)], false);
        let raw = host.state.db.lock().unwrap().scan_checkpoint(&id).unwrap().unwrap();
        let mut widened: serde_json::Value = serde_json::from_str(&raw).unwrap();
        widened["remainingRoots"] = serde_json::json!([root(&other)]);
        for bad in ["not json".to_string(), widened.to_string()] {
            host.state.db.lock().unwrap().save_paused_checkpoint(&id, &bad, 0, 0).unwrap();
            let err = prepare_resume(&host.state, &id).err().unwrap();
            assert_eq!(err.code, "CHECKPOINT_INVALID");
            assert_eq!(session(&host, &id).status, "paused");
        }
        host.state.db.lock().unwrap().save_paused_checkpoint(&id, &raw, 0, 0).unwrap();
        drop(dir);
        assert!(prepare_resume(&host.state, &id).is_err());
        assert_eq!(session(&host, &id).status, "paused");
        assert!(host.state.active_task.lock().unwrap().is_none());
    }

    #[test]
    fn storage_failure_fails_the_scan() {
        let dir = fixture(2);
        let host = host();
        let job = prepare_start(&host.state, "disk", vec![root(&dir)], true, false).unwrap();
        let id = job.session_id.clone();
        host.state.db.lock().unwrap().connection().execute_batch("DROP TABLE detected_files;").unwrap();
        run_walk(&host, job);
        assert_eq!(session(&host, &id).status, "failed");
    }

    #[test]
    fn worker_panic_fails_the_scan_and_frees_the_slot() {
        let dir = fixture(1);
        let mut host = host();
        host.panic_on_progress = true;
        let id = start_directory_task(host.clone(), "custom", &root(&dir), false).unwrap();
        wait_for(&host, events::SCAN_ERROR);
        assert_eq!(session(&host, &id).status, "failed");
        assert!(host.state.active_task.lock().unwrap().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn forward_slash_roots_store_native_paths() {
        let dir = fixture(1);
        let host = host();
        let spelled = format!("{}/", root(&dir).replace('\\', "/"));
        let id = start_directory_task(host.clone(), "custom", &spelled, false).unwrap();
        wait_for(&host, events::SCAN_COMPLETED);
        let db = host.state.db.lock().unwrap();
        assert!(!db.list_detected_files(&id, 1, 0).unwrap()[0].path.contains('/'));
    }

    #[test]
    fn load_modes_rest_for_different_times() {
        assert!(throttle_for("low") > throttle_for("balanced"));
        assert!(throttle_for("balanced") > throttle_for("performance"));
        assert!(throttle_for("performance").is_zero());
    }

    #[test]
    fn disk_analysis_stores_duplicates() {
        let dir = fixture(3);
        let host = host();
        let job = prepare_start(&host.state, "disk", vec![root(&dir)], true, false).unwrap();
        let id = job.session_id.clone();
        run_walk(&host, job);
        let groups = host.state.db.lock().unwrap().list_duplicate_groups(&id).unwrap();
        assert_eq!(groups[0].members.len(), 3);
    }
}
