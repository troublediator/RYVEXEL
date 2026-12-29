use rusqlite::params;
use serde::Serialize;
use uuid::Uuid;

use crate::error::DbError;
use crate::Database;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineItemRecord {
    pub id: String,
    pub original_path: String,
    pub stored_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub reason: String,
    pub detection_id: Option<String>,
    pub quarantined_at: String,
    pub restored_at: Option<String>,
    pub deleted_at: Option<String>,
    pub status: String,
    pub metadata_json: String,
}

#[derive(Debug, Clone)]
pub struct QuarantineInsert {
    pub id: String,
    pub original_path: String,
    pub stored_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub reason: String,
    pub detection_id: Option<String>,
    pub metadata_json: String,
}

impl Database {
    pub fn insert_quarantine_item(&self, item: &QuarantineInsert) -> Result<(), DbError> {
        self.connection().execute(
            "INSERT INTO quarantine_items (
                id, original_path, stored_path, sha256, size_bytes, reason, detection_id,
                quarantined_at, status, metadata_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'quarantined', ?9)",
            params![
                item.id,
                item.original_path,
                item.stored_path,
                item.sha256,
                item.size_bytes,
                item.reason,
                item.detection_id,
                crate::utc_now(),
                item.metadata_json
            ],
        )?;
        Ok(())
    }

    pub fn list_quarantine_items(&self) -> Result<Vec<QuarantineItemRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, original_path, stored_path, sha256, size_bytes, reason, detection_id,
                    quarantined_at, restored_at, deleted_at, status, metadata_json
             FROM quarantine_items
             ORDER BY quarantined_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(QuarantineItemRecord {
                id: row.get(0)?,
                original_path: row.get(1)?,
                stored_path: row.get(2)?,
                sha256: row.get(3)?,
                size_bytes: row.get(4)?,
                reason: row.get(5)?,
                detection_id: row.get(6)?,
                quarantined_at: row.get(7)?,
                restored_at: row.get(8)?,
                deleted_at: row.get(9)?,
                status: row.get(10)?,
                metadata_json: row.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn get_quarantine_item(&self, id: &str) -> Result<Option<QuarantineItemRecord>, DbError> {
        Ok(self
            .list_quarantine_items()?
            .into_iter()
            .find(|item| item.id == id))
    }

    pub fn update_quarantine_status(
        &self,
        id: &str,
        status: &str,
        restored: bool,
        deleted: bool,
        metadata_json: Option<&str>,
    ) -> Result<(), DbError> {
        let now = crate::utc_now();
        self.connection().execute(
            "UPDATE quarantine_items
             SET status = ?2,
                 restored_at = CASE WHEN ?3 THEN ?5 ELSE restored_at END,
                 deleted_at = CASE WHEN ?4 THEN ?5 ELSE deleted_at END,
                 metadata_json = COALESCE(?6, metadata_json)
             WHERE id = ?1",
            params![id, status, restored, deleted, now, metadata_json],
        )?;
        Ok(())
    }

    pub fn insert_cleanup_history(
        &self,
        category: &str,
        preview_json: &str,
        status: &str,
    ) -> Result<String, DbError> {
        let id = Uuid::new_v4().to_string();
        self.connection().execute(
            "INSERT INTO cleanup_history (
                id, category, preview_json, started_at, status
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, category, preview_json, crate::utc_now(), status],
        )?;
        Ok(id)
    }

    pub fn finish_cleanup_history(
        &self,
        id: &str,
        result_json: &str,
        bytes_freed: i64,
        files_deleted: i64,
        files_failed: i64,
        status: &str,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE cleanup_history
             SET result_json = ?2, bytes_freed = ?3, files_deleted = ?4, files_failed = ?5,
                 finished_at = ?6, status = ?7
             WHERE id = ?1",
            params![
                id,
                result_json,
                bytes_freed,
                files_deleted,
                files_failed,
                crate::utc_now(),
                status
            ],
        )?;
        Ok(())
    }

    pub fn cleanup_status(&self, id: &str) -> Result<Option<String>, DbError> {
        use rusqlite::OptionalExtension;
        Ok(self
            .connection()
            .query_row(
                "SELECT status FROM cleanup_history WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn get_cleanup_preview(&self, id: &str) -> Result<Option<(String, String)>, DbError> {
        let mut stmt = self
            .connection()
            .prepare("SELECT category, preview_json FROM cleanup_history WHERE id = ?1")?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some((row.get(0)?, row.get(1)?)))
        } else {
            Ok(None)
        }
    }
}
