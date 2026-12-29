use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use ryvexel_db::{Database, SessionAnalysisFile, ThreatDetectionInsert, ThreatDetectionRecord};
use ryvexel_detect::{
    analyze_file, detector_status, shipped_engine, wording_claims_confirmation, AnalysisOutcome,
    DetectorStatus,
};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const STATUS_METRIC: &str = "threat_detection";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreatScanSnapshot {
    pub status: DetectorStatus,
    pub detections: Vec<ThreatDetectionRecord>,
    pub files_analyzed: usize,
    pub files_skipped: usize,
    pub corrupt_pe_files: usize,
}

const FLUSH_EVERY: usize = 128;

/// Runs `work` with database access, so file I/O can happen outside the lock.
pub type DbAccess<'a> = &'a dyn Fn(&mut dyn FnMut(&Database) -> Result<(), AppError>) -> Result<(), AppError>;

#[cfg(test)]
pub fn analyze_session(db: &Database, session_id: &str) -> Result<ThreatScanSnapshot, AppError> {
    analyze_session_scoped(&|work| work(db), session_id, None, &AtomicBool::new(false))?
        .ok_or_else(|| AppError::new("INTERNAL", "Analysis was cancelled.", None))
}

#[cfg(test)]
pub fn analyze_session_scoped(
    access: DbAccess,
    session_id: &str,
    roots: Option<&[String]>,
    cancel: &AtomicBool,
) -> Result<Option<ThreatScanSnapshot>, AppError> {
    analyze_session_throttled(access, session_id, roots, cancel, std::time::Duration::ZERO)
}

/// Analyze stored files, resting for `throttle` after each batch. Returns
/// `None` when cancelled. With `roots`, a path outside them or reached
/// through a link is skipped and never opened.
pub fn analyze_session_throttled(
    access: DbAccess,
    session_id: &str,
    roots: Option<&[String]>,
    cancel: &AtomicBool,
    throttle: std::time::Duration,
) -> Result<Option<ThreatScanSnapshot>, AppError> {
    let engine = shipped_engine();
    let mut files: Vec<SessionAnalysisFile> = Vec::new();
    access(&mut |db| {
        files = db.list_session_analysis_files(session_id)?;
        Ok(())
    })?;
    let mut inserts = Vec::new();
    let mut updates: Vec<(String, Option<String>, String)> = Vec::new();
    let mut files_analyzed = 0;
    let mut files_skipped = 0;
    let mut corrupt_pe_files = 0;
    let flush = |updates: &mut Vec<(String, Option<String>, String)>| {
        access(&mut |db| Ok(db.update_file_analyses(session_id, updates)?))?;
        updates.clear();
        Ok::<(), AppError>(())
    };

    for file in files {
        if cancel.load(Ordering::Relaxed) {
            flush(&mut updates)?;
            return Ok(None);
        }
        if file.file_type != "file" {
            continue;
        }
        let outcome = if roots.is_some_and(|roots| !crate::scanner::path_in_scope(&file.path, roots)) {
            AnalysisOutcome::Skipped {
                reason: "path is outside the scan scope".into(),
            }
        } else {
            analyze_file(&engine, Path::new(&file.path), cancel)
        };
        if cancel.load(Ordering::Relaxed) {
            flush(&mut updates)?;
            return Ok(None);
        }
        match outcome {
            AnalysisOutcome::Skipped { reason } => {
                files_skipped += 1;
                updates.push((file.path, None, reason));
            }
            AnalysisOutcome::Analyzed(result) => {
                files_analyzed += 1;
                if result.analysis_status.starts_with("pe_corrupt") {
                    corrupt_pe_files += 1;
                }
                updates.push((file.path, result.sha256, result.analysis_status));
                for detection in result.detections {
                    if wording_claims_confirmation(&detection.wording) {
                        return Err(AppError::new(
                            "INTERNAL",
                            "A detection used a forbidden confirmation wording.",
                            None,
                        ));
                    }
                    inserts.push(ThreatDetectionInsert {
                        category: detection.category,
                        severity: detection.severity,
                        confidence: detection.confidence,
                        path: detection.path,
                        sha256: detection.sha256,
                        reasons_json: serde_json::to_string(&detection.reasons)
                            .unwrap_or_else(|_| "[]".into()),
                        rule_source: detection.rule_source,
                        wording: detection.wording,
                    });
                }
            }
        }
        if updates.len() >= FLUSH_EVERY {
            flush(&mut updates)?;
            if !throttle.is_zero() {
                std::thread::sleep(throttle);
            }
        }
    }
    flush(&mut updates)?;

    let mut stored = None;
    access(&mut |db| {
        db.replace_threat_detections(session_id, &inserts)?;
        let snapshot = ThreatScanSnapshot {
            status: detector_status(&engine),
            detections: db.list_threat_detections(session_id)?,
            files_analyzed,
            files_skipped,
            corrupt_pe_files,
        };
        db.put_scan_result(
            session_id,
            STATUS_METRIC,
            &serde_json::to_string(&snapshot).map_err(|err| {
                AppError::new(
                    "INTERNAL",
                    "Threat detection results could not be serialized.",
                    Some(err.to_string()),
                )
            })?,
        )?;
        stored = Some(snapshot);
        Ok(())
    })?;
    Ok(stored)
}

pub fn load_snapshot(
    db: &Database,
    session_id: &str,
) -> Result<Option<ThreatScanSnapshot>, AppError> {
    let Some(raw) = db.get_scan_result(session_id, STATUS_METRIC)? else {
        return Ok(None);
    };
    let snapshot = serde_json::from_str(&raw).map_err(|err| {
        AppError::new(
            "DATABASE_ERROR",
            "Stored threat detection results could not be read.",
            Some(err.to_string()),
        )
    })?;
    Ok(Some(snapshot))
}
