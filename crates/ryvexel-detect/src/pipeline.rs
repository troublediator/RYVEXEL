use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use std::io::Read;

use ryvexel_paths::{open_regular_file, sha256_file};
use serde::{Deserialize, Serialize};

use crate::authenticode::{verify_authenticode, SignatureReport, SignatureState};
use crate::hash_db::{shipped_indicator_database, IndicatorDatabase};
use crate::pe::{parse_pe, writable_executable_sections, PeParse};
use crate::wording::{hash_match_wording, heuristic_wording, wording_claims_confirmation};
use crate::yara_slot::{scan_bytes, shipped_yara_engine, YaraEngine, YaraStatus};

const MAX_STATIC_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectorStatus {
    pub indicator_database_installed: bool,
    pub indicator_source: String,
    pub indicator_label: String,
    pub indicator_version: String,
    pub indicator_license: String,
    pub indicator_count: usize,
    pub yara: YaraStatus,
    pub authenticode: String,
    pub behavioral: String,
    pub notes: Vec<String>,
}

pub struct EngineConfig {
    pub indicators: IndicatorDatabase,
    pub yara: YaraEngine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectionRecord {
    pub category: String,
    pub severity: String,
    pub confidence: String,
    pub path: String,
    pub sha256: Option<String>,
    pub reasons: Vec<String>,
    pub rule_source: String,
    pub wording: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileAnalysis {
    pub path: String,
    pub sha256: Option<String>,
    pub analysis_status: String,
    pub pe: PeParse,
    pub signature: SignatureReport,
    pub detections: Vec<DetectionRecord>,
}

#[derive(Debug, Clone)]
pub enum AnalysisOutcome {
    Analyzed(FileAnalysis),
    Skipped { reason: String },
}

pub fn shipped_engine() -> EngineConfig {
    EngineConfig {
        indicators: shipped_indicator_database(),
        yara: shipped_yara_engine(),
    }
}

pub fn detector_status(engine: &EngineConfig) -> DetectorStatus {
    let mut notes = vec![
        "This pipeline does not promise complete detection and does not replace Microsoft Defender.".into(),
    ];
    if !engine.indicators.installed {
        notes.push(engine.indicators.label.clone());
        notes.push(
            "An empty indicator database is not evidence that scanned files are clean.".into(),
        );
    }
    notes.push(engine.yara.status.note.clone());
    notes.push(
        "Behavioral signals from startup, services, processes, and network tables are not collected in this slice.".into(),
    );
    DetectorStatus {
        indicator_database_installed: engine.indicators.installed,
        indicator_source: engine.indicators.source.clone(),
        indicator_label: engine.indicators.label.clone(),
        indicator_version: engine.indicators.version.clone(),
        indicator_license: engine.indicators.license.clone(),
        indicator_count: engine.indicators.len(),
        yara: engine.yara.status.clone(),
        authenticode: authenticode_availability(),
        behavioral: "unavailable".into(),
        notes,
    }
}

pub fn analyze_file(engine: &EngineConfig, path: &Path, cancel: &AtomicBool) -> AnalysisOutcome {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(err) => {
            return AnalysisOutcome::Skipped {
                reason: format!("file metadata could not be read: {err}"),
            }
        }
    };
    if !metadata.is_file() {
        return AnalysisOutcome::Skipped {
            reason: "object is not a regular file".into(),
        };
    }

    let sha256 = match sha256_file(path, cancel) {
        Ok(Some(hash)) => Some(hash),
        Ok(None) => {
            return AnalysisOutcome::Skipped {
                reason: "hashing was cancelled".into(),
            }
        }
        Err(err) => {
            return AnalysisOutcome::Skipped {
                reason: format!("file could not be hashed: {err}"),
            }
        }
    };

    let mut analysis_status = "hashed".to_string();
    let mut detections = Vec::new();
    let display = path.display().to_string();

    if let (Some(hash), true) = (sha256.as_deref(), engine.indicators.installed) {
        if let Some(indicator) = engine.indicators.lookup(hash) {
            detections.push(DetectionRecord {
                category: indicator.category.clone(),
                severity: normalize_level(&indicator.severity),
                confidence: "high".into(),
                path: display.clone(),
                sha256: sha256.clone(),
                reasons: vec![format!(
                    "SHA-256 matched local indicator {} from {}",
                    indicator.name, engine.indicators.source
                )],
                rule_source: engine.indicators.source.clone(),
                wording: hash_match_wording(&engine.indicators.source),
            });
        }
    }

    let signature = verify_authenticode(path);
    let bytes = if metadata.len() <= MAX_STATIC_BYTES {
        read_bounded(path).ok()
    } else {
        analysis_status = "hashed_too_large_for_static".into();
        None
    };

    let pe = match &bytes {
        Some(data) => parse_pe(data),
        None => PeParse::NotPe,
    };
    match &pe {
        PeParse::Parsed(info) => {
            analysis_status = "pe_parsed".into();
            let wx = writable_executable_sections(info);
            if !wx.is_empty() {
                detections.push(heuristic_detection(
                    &display,
                    sha256.clone(),
                    "suspicious_loader",
                    "medium",
                    "low",
                    vec![format!(
                        "PE section(s) {} are both writable and executable",
                        wx.join(", ")
                    )],
                    "pe-static",
                ));
            }
        }
        PeParse::Corrupt { reason } => {
            analysis_status = format!("pe_corrupt: {reason}");
        }
        PeParse::NotPe => {}
    }

    if signature.state == SignatureState::Invalid {
        detections.push(heuristic_detection(
            &display,
            sha256.clone(),
            "unknown_suspicious_executable",
            "low",
            "low",
            vec![signature.reason.clone()],
            "authenticode",
        ));
    }

    if let Some(data) = &bytes {
        match scan_bytes(&engine.yara, data) {
            Ok(matches) => {
                for rule in matches {
                    detections.push(heuristic_detection(
                        &display,
                        sha256.clone(),
                        "unknown_suspicious_executable",
                        "medium",
                        "medium",
                        vec![format!("YARA rule {rule} matched")],
                        &engine.yara.status.source,
                    ));
                }
            }
            Err(reason) => {
                analysis_status = format!("{analysis_status}; yara_error: {reason}");
            }
        }
    }

    for detection in &detections {
        debug_assert!(!wording_claims_confirmation(&detection.wording));
    }

    AnalysisOutcome::Analyzed(FileAnalysis {
        path: display,
        sha256,
        analysis_status,
        pe,
        signature,
        detections: correlate(detections),
    })
}

fn read_bounded(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_regular_file(path)?
        .take(MAX_STATIC_BYTES)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn heuristic_detection(
    path: &str,
    sha256: Option<String>,
    category: &str,
    severity: &str,
    confidence: &str,
    reasons: Vec<String>,
    rule_source: &str,
) -> DetectionRecord {
    DetectionRecord {
        category: category.into(),
        severity: severity.into(),
        confidence: confidence.into(),
        path: path.into(),
        sha256,
        reasons,
        rule_source: rule_source.into(),
        wording: heuristic_wording(),
    }
}

fn correlate(detections: Vec<DetectionRecord>) -> Vec<DetectionRecord> {
    if detections.len() <= 1 {
        return detections;
    }
    let mut hash_hits = Vec::new();
    let mut heuristics = Vec::new();
    for detection in detections {
        if detection
            .wording
            .starts_with("Match with a local indicator")
        {
            hash_hits.push(detection);
        } else {
            heuristics.push(detection);
        }
    }
    if heuristics.is_empty() {
        return hash_hits;
    }
    let mut combined = heuristics.remove(0);
    for extra in heuristics {
        combined.reasons.extend(extra.reasons);
        combined.severity = higher_level(&combined.severity, &extra.severity);
        combined.confidence = higher_level(&combined.confidence, &extra.confidence);
    }
    hash_hits.push(combined);
    hash_hits
}

fn normalize_level(value: &str) -> String {
    match value {
        "critical" | "high" | "medium" | "low" | "informational" => value.into(),
        _ => "informational".into(),
    }
}

fn higher_level(left: &str, right: &str) -> String {
    if level_rank(right) > level_rank(left) {
        right.into()
    } else {
        left.into()
    }
}

fn level_rank(value: &str) -> u8 {
    match value {
        "critical" => 5,
        "high" => 4,
        "medium" => 3,
        "low" => 2,
        _ => 1,
    }
}

fn authenticode_availability() -> String {
    #[cfg(windows)]
    {
        "WinVerifyTrust".into()
    }
    #[cfg(not(windows))]
    {
        "unavailable".into()
    }
}
