use std::path::Path;
use std::sync::atomic::AtomicBool;

use ryvexel_db::{Database, ThreatDetectionInsert, ThreatDetectionRecord};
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

pub fn analyze_session(db: &Database, session_id: &str) -> Result<ThreatScanSnapshot, AppError> {
    let engine = shipped_engine();
    let files = db.list_session_analysis_files(session_id)?;
    let cancel = AtomicBool::new(false);
    let mut inserts = Vec::new();
    let mut files_analyzed = 0;
    let mut files_skipped = 0;
    let mut corrupt_pe_files = 0;

    for file in files {
        if file.file_type != "file" {
            continue;
        }
        match analyze_file(&engine, Path::new(&file.path), &cancel) {
            AnalysisOutcome::Skipped { reason } => {
                files_skipped += 1;
                let _ = db.update_file_analysis_status(session_id, &file.path, &reason);
            }
            AnalysisOutcome::Analyzed(result) => {
                files_analyzed += 1;
                if result.analysis_status.starts_with("pe_corrupt") {
                    corrupt_pe_files += 1;
                }
                if let Some(hash) = &result.sha256 {
                    db.update_file_hash(session_id, &file.path, hash, &result.analysis_status)?;
                } else {
                    db.update_file_analysis_status(
                        session_id,
                        &file.path,
                        &result.analysis_status,
                    )?;
                }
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
    }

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
    Ok(snapshot)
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
