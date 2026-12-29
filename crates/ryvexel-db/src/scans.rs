use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use uuid::Uuid;

use crate::error::DbError;
use crate::Database;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSessionRecord {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub load_mode: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub files_checked: i64,
    pub files_skipped: i64,
    pub threats_found: i64,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DetectedFileInsert {
    pub path: String,
    pub size_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub sha256: Option<String>,
    pub skip_reason: Option<String>,
    pub analysis_status: String,
}

#[derive(Debug, Clone)]
pub struct FileMetadataInsert {
    pub path: String,
    pub name: String,
    pub extension: Option<String>,
    pub size_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub created_at_fs: Option<String>,
    pub modified_at_fs: Option<String>,
    pub accessed_at_fs: Option<String>,
    pub sha256: Option<String>,
    pub volume_serial: Option<String>,
    pub file_index: Option<String>,
    pub hardlink_count: Option<i64>,
    pub file_type: String,
    pub analysis_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedFileRecord {
    pub id: String,
    pub path: String,
    pub name: String,
    pub size_bytes: i64,
    pub allocated_bytes: Option<i64>,
    pub created_at_fs: Option<String>,
    pub modified_at_fs: Option<String>,
    pub accessed_at_fs: Option<String>,
    pub sha256: Option<String>,
    pub skip_reason: Option<String>,
    pub analysis_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskFolderTotal {
    pub path: String,
    pub file_count: i64,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskTypeTotal {
    pub extension: String,
    pub file_count: i64,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroupRecord {
    pub id: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub hardlink_only: bool,
    pub wasted_bytes: i64,
    pub members: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroupInsert {
    pub sha256: String,
    pub size_bytes: i64,
    pub hardlink_only: bool,
    pub wasted_bytes: i64,
    pub members: Vec<(String, Option<String>, Option<String>)>,
}

impl Database {
    pub fn create_scan_session(
        &self,
        kind: &str,
        load_mode: &str,
        started_at: &str,
    ) -> Result<String, DbError> {
        let id = Uuid::new_v4().to_string();
        self.connection().execute(
            "INSERT INTO scan_sessions (
                id, kind, status, load_mode, started_at, files_checked, files_skipped, threats_found
             ) VALUES (?1, ?2, 'running', ?3, ?4, 0, 0, 0)",
            params![id, kind, load_mode, started_at],
        )?;
        Ok(id)
    }

    pub fn update_scan_progress(
        &self,
        session_id: &str,
        files_checked: i64,
        files_skipped: i64,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE scan_sessions SET files_checked = ?2, files_skipped = ?3 WHERE id = ?1",
            params![session_id, files_checked, files_skipped],
        )?;
        Ok(())
    }

    pub fn save_paused_checkpoint(
        &self,
        session_id: &str,
        checkpoint_json: &str,
        files_checked: i64,
        files_skipped: i64,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE scan_sessions
             SET status = 'paused', finished_at = NULL, checkpoint_json = ?2,
                 files_checked = ?3, files_skipped = ?4, error_code = NULL, error_message = NULL
             WHERE id = ?1",
            params![session_id, checkpoint_json, files_checked, files_skipped],
        )?;
        Ok(())
    }

    pub fn scan_checkpoint(&self, session_id: &str) -> Result<Option<String>, DbError> {
        let value = self
            .connection()
            .query_row(
                "SELECT checkpoint_json FROM scan_sessions WHERE id = ?1",
                params![session_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        Ok(value)
    }

    pub fn mark_scan_running(&self, session_id: &str) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE scan_sessions SET status = 'running', finished_at = NULL WHERE id = ?1 AND status = 'paused'",
            params![session_id],
        )?;
        Ok(())
    }

    /// Close sessions left `running` by a process that exited mid-scan.
    pub fn fail_interrupted_sessions(&self, finished_at: &str) -> Result<usize, DbError> {
        Ok(self.connection().execute(
            "UPDATE scan_sessions
             SET status = 'failed', finished_at = ?1, checkpoint_json = NULL,
                 error_code = 'SCAN_INTERRUPTED',
                 error_message = 'The application closed before this scan finished.'
             WHERE status = 'running'",
            params![finished_at],
        )?)
    }

    pub fn paused_scan_session(&self) -> Result<Option<ScanSessionRecord>, DbError> {
        let id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM scan_sessions WHERE status = 'paused' ORDER BY started_at DESC, rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match id {
            Some(id) => self.get_scan_session(&id),
            None => Ok(None),
        }
    }

    pub fn finish_scan_session(
        &self,
        session_id: &str,
        status: &str,
        finished_at: &str,
        files_checked: i64,
        files_skipped: i64,
        error_code: Option<&str>,
        error_message: Option<&str>,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "UPDATE scan_sessions
             SET status = ?2, finished_at = ?3, files_checked = ?4, files_skipped = ?5,
                 error_code = ?6, error_message = ?7, checkpoint_json = NULL
             WHERE id = ?1",
            params![
                session_id,
                status,
                finished_at,
                files_checked,
                files_skipped,
                error_code,
                error_message
            ],
        )?;
        Ok(())
    }

    pub fn insert_walk_batch(
        &self,
        session_id: &str,
        files: &[DetectedFileInsert],
        metadata: &[FileMetadataInsert],
    ) -> Result<(), DbError> {
        let tx = self.connection().unchecked_transaction()?;
        for file in files {
            tx.prepare_cached(
                "INSERT INTO detected_files (
                    id, session_id, path, size_bytes, allocated_bytes, sha256, skip_reason, analysis_status
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?
            .execute(
                params![
                    Uuid::new_v4().to_string(),
                    session_id,
                    file.path,
                    file.size_bytes,
                    file.allocated_bytes,
                    file.sha256,
                    file.skip_reason,
                    file.analysis_status
                ],
            )?;
        }
        for item in metadata {
            tx.prepare_cached(
                "INSERT INTO file_metadata (
                    id, path, name, extension, size_bytes, allocated_bytes,
                    created_at_fs, modified_at_fs, accessed_at_fs, sha256, sha256_computed_at,
                    volume_serial, file_index, hardlink_count, file_type, analysis_status, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                 ON CONFLICT(path) DO UPDATE SET
                    name = excluded.name,
                    extension = excluded.extension,
                    size_bytes = excluded.size_bytes,
                    allocated_bytes = excluded.allocated_bytes,
                    created_at_fs = excluded.created_at_fs,
                    modified_at_fs = excluded.modified_at_fs,
                    accessed_at_fs = excluded.accessed_at_fs,
                    sha256 = COALESCE(excluded.sha256, file_metadata.sha256),
                    sha256_computed_at = COALESCE(excluded.sha256_computed_at, file_metadata.sha256_computed_at),
                    volume_serial = excluded.volume_serial,
                    file_index = excluded.file_index,
                    hardlink_count = excluded.hardlink_count,
                    file_type = excluded.file_type,
                    analysis_status = excluded.analysis_status,
                    updated_at = excluded.updated_at",
            )?
            .execute(
                params![
                    Uuid::new_v4().to_string(),
                    item.path,
                    item.name,
                    item.extension,
                    item.size_bytes,
                    item.allocated_bytes,
                    item.created_at_fs,
                    item.modified_at_fs,
                    item.accessed_at_fs,
                    item.sha256,
                    item.sha256.as_ref().map(|_| crate::utc_now()),
                    item.volume_serial,
                    item.file_index,
                    item.hardlink_count,
                    item.file_type,
                    item.analysis_status,
                    crate::utc_now()
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn put_scan_result(
        &self,
        session_id: &str,
        metric: &str,
        value_json: &str,
    ) -> Result<(), DbError> {
        self.connection().execute(
            "INSERT INTO scan_results (id, session_id, metric, value_json)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(session_id, metric) DO UPDATE SET value_json = excluded.value_json",
            params![Uuid::new_v4().to_string(), session_id, metric, value_json],
        )?;
        Ok(())
    }

    pub fn get_scan_session(&self, session_id: &str) -> Result<Option<ScanSessionRecord>, DbError> {
        let record = self
            .connection()
            .query_row(
                "SELECT id, kind, status, load_mode, started_at, finished_at,
                        files_checked, files_skipped, threats_found, error_code, error_message
                 FROM scan_sessions WHERE id = ?1",
                params![session_id],
                |row| {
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
                },
            )
            .optional()?;
        Ok(record)
    }

    pub fn list_detected_files(
        &self,
        session_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<DetectedFileRecord>, DbError> {
        self.search_detected_files(session_id, "", limit, offset)
    }

    /// Literal, ASCII case-insensitive substring search over stored paths.
    pub fn search_detected_files(
        &self,
        session_id: &str,
        query: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<DetectedFileRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT d.id, d.path, COALESCE(m.name, d.path), d.size_bytes, d.allocated_bytes,
                    m.created_at_fs, m.modified_at_fs, m.accessed_at_fs, d.sha256,
                    d.skip_reason, d.analysis_status
             FROM detected_files d
             LEFT JOIN file_metadata m ON m.path = d.path
             WHERE d.session_id = ?1 AND (?4 = '' OR instr(lower(d.path), lower(?4)) > 0)
             ORDER BY d.size_bytes DESC, d.path ASC
             LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![session_id, limit, offset, query], |row| {
            Ok(DetectedFileRecord {
                id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                size_bytes: row.get(3)?,
                allocated_bytes: row.get(4)?,
                created_at_fs: row.get(5)?,
                modified_at_fs: row.get(6)?,
                accessed_at_fs: row.get(7)?,
                sha256: row.get(8)?,
                skip_reason: row.get(9)?,
                analysis_status: row.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn detected_file_count(&self, session_id: &str) -> Result<i64, DbError> {
        let count = self.connection().query_row(
            "SELECT COUNT(*) FROM detected_files WHERE session_id = ?1",
            params![session_id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    pub fn search_detected_file_count(&self, session_id: &str, query: &str) -> Result<i64, DbError> {
        if query.is_empty() {
            return self.detected_file_count(session_id);
        }
        Ok(self.connection().query_row(
            "SELECT COUNT(*) FROM detected_files
             WHERE session_id = ?1 AND instr(lower(path), lower(?2)) > 0",
            params![session_id, query],
            |row| row.get(0),
        )?)
    }

    pub fn session_size_totals(&self, session_id: &str) -> Result<(i64, Option<i64>), DbError> {
        let (size, allocated, allocated_missing): (i64, i64, i64) = self.connection().query_row(
            "SELECT COALESCE(SUM(size_bytes), 0),
                    COALESCE(SUM(allocated_bytes), 0),
                    SUM(CASE WHEN allocated_bytes IS NULL AND skip_reason IS NULL THEN 1 ELSE 0 END)
             FROM detected_files
             WHERE session_id = ?1 AND skip_reason IS NULL",
            params![session_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, Option<i64>>(2)?.unwrap_or(0))),
        )?;
        let allocated = if allocated_missing > 0 {
            None
        } else {
            Some(allocated)
        };
        Ok((size, allocated))
    }

    pub fn disk_folder_totals(
        &self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<DiskFolderTotal>, DbError> {
        let files = self.checked_file_sizes(session_id)?;
        let mut totals: std::collections::BTreeMap<String, (i64, i64)> =
            std::collections::BTreeMap::new();
        for (path, size_bytes) in files {
            let folder = parent_directory(&path);
            let entry = totals.entry(folder).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += size_bytes;
        }
        let mut rows: Vec<DiskFolderTotal> = totals
            .into_iter()
            .map(|(path, (file_count, size_bytes))| DiskFolderTotal {
                path,
                file_count,
                size_bytes,
            })
            .collect();
        rows.sort_by(|left, right| {
            right
                .size_bytes
                .cmp(&left.size_bytes)
                .then_with(|| left.path.cmp(&right.path))
        });
        rows.truncate(limit.max(0) as usize);
        Ok(rows)
    }

    pub fn disk_type_totals(&self, session_id: &str) -> Result<Vec<DiskTypeTotal>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT LOWER(COALESCE(m.extension, '')), COUNT(*), COALESCE(SUM(d.size_bytes), 0)
             FROM detected_files d
             LEFT JOIN file_metadata m ON m.path = d.path
             WHERE d.session_id = ?1 AND d.skip_reason IS NULL
             GROUP BY 1
             ORDER BY 3 DESC, 1 ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            let extension: String = row.get(0)?;
            Ok(DiskTypeTotal {
                extension: if extension.is_empty() {
                    "(no extension)".into()
                } else {
                    extension
                },
                file_count: row.get(1)?,
                size_bytes: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn checked_file_sizes(&self, session_id: &str) -> Result<Vec<(String, i64)>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT path, size_bytes FROM detected_files
             WHERE session_id = ?1 AND skip_reason IS NULL",
        )?;
        let rows = stmt.query_map(params![session_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn replace_duplicate_groups(
        &self,
        session_id: &str,
        groups: &[DuplicateGroupInsert],
    ) -> Result<(), DbError> {
        let tx = self.connection().unchecked_transaction()?;
        tx.execute(
            "DELETE FROM duplicate_groups WHERE session_id = ?1",
            params![session_id],
        )?;
        for group in groups {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO duplicate_groups (id, session_id, sha256, size_bytes, hardlink_only, wasted_bytes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    session_id,
                    group.sha256,
                    group.size_bytes,
                    if group.hardlink_only { 1 } else { 0 },
                    group.wasted_bytes
                ],
            )?;
            for (path, volume, index) in &group.members {
                tx.execute(
                    "INSERT INTO duplicate_group_members (group_id, path, volume_serial, file_index)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![id, path, volume, index],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_duplicate_groups(
        &self,
        session_id: &str,
    ) -> Result<Vec<DuplicateGroupRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, sha256, size_bytes, hardlink_only, wasted_bytes
             FROM duplicate_groups WHERE session_id = ?1
             ORDER BY wasted_bytes DESC, sha256 ASC",
        )?;
        let groups = stmt.query_map(params![session_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for group in groups {
            let (id, sha256, size_bytes, hardlink_only, wasted_bytes) = group?;
            let mut member_stmt = self.connection().prepare_cached(
                "SELECT path FROM duplicate_group_members WHERE group_id = ?1 ORDER BY path",
            )?;
            let members = member_stmt
                .query_map(params![id], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            out.push(DuplicateGroupRecord {
                id,
                sha256,
                size_bytes,
                hardlink_only: hardlink_only == 1,
                wasted_bytes,
                members,
            });
        }
        Ok(out)
    }

    pub fn latest_scanner_session(&self) -> Result<Option<ScanSessionRecord>, DbError> {
        let id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM scan_sessions
                 WHERE kind IN ('quick', 'full', 'custom')
                 ORDER BY (status IN ('running', 'paused')) DESC, started_at DESC, rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match id {
            Some(id) => self.get_scan_session(&id),
            None => Ok(None),
        }
    }

    pub fn latest_session_of_kind(
        &self,
        kind: &str,
    ) -> Result<Option<ScanSessionRecord>, DbError> {
        let id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM scan_sessions WHERE kind = ?1 ORDER BY started_at DESC LIMIT 1",
                params![kind],
                |row| row.get(0),
            )
            .optional()?;
        match id {
            Some(id) => self.get_scan_session(&id),
            None => Ok(None),
        }
    }
}

fn parent_directory(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(0) => trimmed[..1].to_string(),
        Some(2) if trimmed.as_bytes()[1] == b':' => trimmed[..3].to_string(),
        Some(index) => trimmed[..index].to_string(),
        None => trimmed.to_string(),
    }
}
