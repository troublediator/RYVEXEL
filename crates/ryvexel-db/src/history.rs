use rusqlite::params;
use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use crate::error::DbError;
use crate::scans::ScanSessionRecord;
use crate::threats::ThreatDetectionRecord;
use crate::Database;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLimits {
    pub session_limit: i64,
    pub max_age_days: i64,
    pub cutoff: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupHistoryRecord {
    pub id: String,
    pub category: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub bytes_freed: Option<i64>,
    pub files_deleted: Option<i64>,
    pub files_failed: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineHistoryRecord {
    pub id: String,
    pub original_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub reason: String,
    pub quarantined_at: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySnapshot {
    pub limits: HistoryLimits,
    pub sessions: Vec<ScanSessionRecord>,
    pub detections: Vec<ThreatDetectionRecord>,
    pub cleanups: Vec<CleanupHistoryRecord>,
    pub quarantines: Vec<QuarantineHistoryRecord>,
    pub notes: Vec<String>,
}

impl Database {
    pub fn apply_history_retention(&self) -> Result<HistoryLimits, DbError> {
        let settings = self.get_settings()?;
        let cutoff = age_cutoff(settings.history_max_age_days);
        let tx = self.connection().unchecked_transaction()?;
        // Keep the latest session of each kind so Disk Analyzer and Security
        // Scanner can still load their stored rows after History applies retention.
        let raw_prune = "
            SELECT id FROM scan_sessions
            WHERE status NOT IN ('running', 'paused')
              AND (
                started_at < ?1
                OR id NOT IN (
                    SELECT id FROM scan_sessions
                    WHERE started_at >= ?1
                    ORDER BY started_at DESC
                    LIMIT ?2
                )
              )
              AND id NOT IN (
                SELECT id FROM scan_sessions AS candidate
                WHERE candidate.started_at = (
                    SELECT MAX(started_at) FROM scan_sessions AS latest
                    WHERE latest.kind = candidate.kind
                )
              )";
        tx.execute(
            &format!("DELETE FROM detected_files WHERE session_id IN ({raw_prune})"),
            params![cutoff, settings.history_session_limit],
        )?;
        tx.execute(
            &format!("DELETE FROM scan_results WHERE session_id IN ({raw_prune})"),
            params![cutoff, settings.history_session_limit],
        )?;
        tx.execute(
            "DELETE FROM scan_sessions
             WHERE status NOT IN ('running', 'paused')
               AND started_at < ?1
               AND id NOT IN (
                 SELECT id FROM scan_sessions AS candidate
                 WHERE candidate.started_at = (
                     SELECT MAX(started_at) FROM scan_sessions AS latest
                     WHERE latest.kind = candidate.kind
                 )
               )",
            params![cutoff],
        )?;
        tx.commit()?;
        Ok(HistoryLimits {
            session_limit: settings.history_session_limit,
            max_age_days: settings.history_max_age_days,
            cutoff,
        })
    }

    pub fn history_snapshot(&self) -> Result<HistorySnapshot, DbError> {
        let limits = self.apply_history_retention()?;
        Ok(HistorySnapshot {
            sessions: self.list_history_sessions(&limits)?,
            detections: self.list_history_detections(&limits)?,
            cleanups: self.list_history_cleanups(&limits)?,
            quarantines: self.list_history_quarantines(&limits)?,
            notes: vec![
                format!(
                    "History shows at most {} scan sessions and records no older than {} days.",
                    limits.session_limit, limits.max_age_days
                ),
                "Raw file lists for sessions outside that window are removed, except the latest session of each kind. Detection, cleanup, and quarantine rows stay until they pass the age limit.".into(),
                "This page lists only records stored in the local database.".into(),
            ],
            limits,
        })
    }

    fn list_history_sessions(
        &self,
        limits: &HistoryLimits,
    ) -> Result<Vec<ScanSessionRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, kind, status, load_mode, started_at, finished_at,
                    files_checked, files_skipped, threats_found, error_code, error_message
             FROM scan_sessions
             WHERE started_at >= ?1
             ORDER BY started_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![limits.cutoff, limits.session_limit], |row| {
            Ok(ScanSessionRecord {
                id: row.get(0)?,
                kind: row.get(1)?,
                status: row.get(2)?,
                load_mode: row.get(3)?,
                started_at: row.get(4)?,
                finished_at: row.get(5)?,
                files_checked: row.get(6)?,
                files_skipped: row.get(7)?,
                threats_found: row.get(8)?,
                error_code: row.get(9)?,
                error_message: row.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_history_detections(
        &self,
        limits: &HistoryLimits,
    ) -> Result<Vec<ThreatDetectionRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, session_id, category, severity, confidence, path, sha256,
                    reasons_json, rule_source, detected_at, status, wording
             FROM threat_detections
             WHERE detected_at >= ?1
             ORDER BY detected_at DESC",
        )?;
        let rows = stmt.query_map(params![limits.cutoff], |row| {
            Ok(ThreatDetectionRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                category: row.get(2)?,
                severity: row.get(3)?,
                confidence: row.get(4)?,
                path: row.get(5)?,
                sha256: row.get(6)?,
                reasons_json: row.get(7)?,
                rule_source: row.get(8)?,
                detected_at: row.get(9)?,
                status: row.get(10)?,
                wording: row.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_history_cleanups(
        &self,
        limits: &HistoryLimits,
    ) -> Result<Vec<CleanupHistoryRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, category, status, started_at, finished_at, bytes_freed, files_deleted, files_failed
             FROM cleanup_history
             WHERE started_at >= ?1
             ORDER BY started_at DESC",
        )?;
        let rows = stmt.query_map(params![limits.cutoff], |row| {
            Ok(CleanupHistoryRecord {
                id: row.get(0)?,
                category: row.get(1)?,
                status: row.get(2)?,
                started_at: row.get(3)?,
                finished_at: row.get(4)?,
                bytes_freed: row.get(5)?,
                files_deleted: row.get(6)?,
                files_failed: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_history_quarantines(
        &self,
        limits: &HistoryLimits,
    ) -> Result<Vec<QuarantineHistoryRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, original_path, sha256, size_bytes, reason, quarantined_at, status
             FROM quarantine_items
             WHERE quarantined_at >= ?1
             ORDER BY quarantined_at DESC",
        )?;
        let rows = stmt.query_map(params![limits.cutoff], |row| {
            Ok(QuarantineHistoryRecord {
                id: row.get(0)?,
                original_path: row.get(1)?,
                sha256: row.get(2)?,
                size_bytes: row.get(3)?,
                reason: row.get(4)?,
                quarantined_at: row.get(5)?,
                status: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

fn age_cutoff(max_age_days: i64) -> String {
    let cutoff = OffsetDateTime::now_utc() - Duration::days(max_age_days);
    cutoff
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}
