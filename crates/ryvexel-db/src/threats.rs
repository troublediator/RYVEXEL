use rusqlite::params;
use serde::Serialize;
use uuid::Uuid;

use crate::error::DbError;
use crate::Database;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreatDetectionRecord {
    pub id: String,
    pub session_id: Option<String>,
    pub category: String,
    pub severity: String,
    pub confidence: String,
    pub path: String,
    pub sha256: Option<String>,
    pub reasons_json: String,
    pub rule_source: String,
    pub detected_at: String,
    pub status: String,
    pub wording: String,
}

#[derive(Debug, Clone)]
pub struct ThreatDetectionInsert {
    pub category: String,
    pub severity: String,
    pub confidence: String,
    pub path: String,
    pub sha256: Option<String>,
    pub reasons_json: String,
    pub rule_source: String,
    pub wording: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAnalysisFile {
    pub path: String,
    pub file_type: String,
}

impl Database {
    pub fn list_session_analysis_files(
        &self,
        session_id: &str,
    ) -> Result<Vec<SessionAnalysisFile>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT d.path, COALESCE(m.file_type, 'file')
             FROM detected_files d
             LEFT JOIN file_metadata m ON m.path = d.path
             WHERE d.session_id = ?1 AND d.skip_reason IS NULL
             ORDER BY d.path ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(SessionAnalysisFile {
                path: row.get(0)?,
                file_type: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn update_file_hash(
        &self,
        session_id: &str,
        path: &str,
        sha256: &str,
        analysis_status: &str,
    ) -> Result<(), DbError> {
        self.update_file_analyses(
            session_id,
            &[(path.to_string(), Some(sha256.to_string()), analysis_status.to_string())],
        )
    }

    /// Store `(path, sha256, analysis_status)` rows in one transaction.
    pub fn update_file_analyses(
        &self,
        session_id: &str,
        rows: &[(String, Option<String>, String)],
    ) -> Result<(), DbError> {
        if rows.is_empty() {
            return Ok(());
        }
        let now = crate::utc_now();
        let tx = self.connection().unchecked_transaction()?;
        {
            let mut detected = tx.prepare_cached(
                "UPDATE detected_files SET sha256 = COALESCE(?3, sha256), analysis_status = ?4
                 WHERE path = ?2 AND session_id = ?1",
            )?;
            let mut metadata = tx.prepare_cached(
                "UPDATE file_metadata
                 SET sha256 = COALESCE(?2, sha256),
                     sha256_computed_at = CASE WHEN ?2 IS NULL THEN sha256_computed_at ELSE ?3 END,
                     analysis_status = ?4, updated_at = ?3
                 WHERE path = ?1",
            )?;
            for (path, sha256, status) in rows {
                detected.execute(params![session_id, path, sha256, status])?;
                metadata.execute(params![path, sha256, now, status])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_file_analysis_status(
        &self,
        session_id: &str,
        path: &str,
        analysis_status: &str,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE detected_files SET analysis_status = ?3 WHERE session_id = ?1 AND path = ?2",
            params![session_id, path, analysis_status],
        )?;
        self.connection().execute(
            "UPDATE file_metadata SET analysis_status = ?2, updated_at = ?3 WHERE path = ?1",
            params![path, analysis_status, crate::utc_now()],
        )?;
        Ok(())
    }

    pub fn replace_threat_detections(
        &self,
        session_id: &str,
        detections: &[ThreatDetectionInsert],
    ) -> Result<(), DbError> {
        let tx = self.connection().unchecked_transaction()?;
        tx.execute(
            "DELETE FROM threat_detections WHERE session_id = ?1",
            params![session_id],
        )?;
        let detected_at = crate::utc_now();
        for detection in detections {
            tx.execute(
                "INSERT INTO threat_detections (
                    id, session_id, category, severity, confidence, path, sha256,
                    reasons_json, rule_source, detected_at, status, wording
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'open', ?11)",
                params![
                    Uuid::new_v4().to_string(),
                    session_id,
                    detection.category,
                    detection.severity,
                    detection.confidence,
                    detection.path,
                    detection.sha256,
                    detection.reasons_json,
                    detection.rule_source,
                    detected_at,
                    detection.wording
                ],
            )?;
        }
        tx.execute(
            "UPDATE scan_sessions SET threats_found = ?2 WHERE id = ?1",
            params![session_id, detections.len() as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_threat_detections(
        &self,
        session_id: &str,
    ) -> Result<Vec<ThreatDetectionRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, session_id, category, severity, confidence, path, sha256,
                    reasons_json, rule_source, detected_at, status, wording
             FROM threat_detections
             WHERE session_id = ?1
             ORDER BY detected_at ASC, path ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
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

    pub fn open_detection_count(&self) -> Result<i64, DbError> {
        let count = self.connection().query_row(
            "SELECT COUNT(*) FROM (
                SELECT DISTINCT path, category, rule_source FROM threat_detections WHERE status = 'open'
             )",
            [],
            |row| row.get(0),
        )?;
        Ok(count)
    }
}
