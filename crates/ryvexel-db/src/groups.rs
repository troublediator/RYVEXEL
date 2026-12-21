use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use uuid::Uuid;

use crate::error::DbError;
use crate::Database;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppRecord {
    pub id: String,
    pub source: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub estimated_size_bytes: Option<i64>,
    pub app_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InstalledAppInsert {
    pub source: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub estimated_size_bytes: Option<i64>,
    pub app_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionGroupFile {
    pub metadata_id: String,
    pub path: String,
    pub name: String,
    pub size_bytes: i64,
    pub volume_serial: Option<String>,
    pub file_index: Option<String>,
    pub publisher: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppFileGroupInsert {
    pub installed_app_id: Option<String>,
    pub display_name: String,
    pub primary_path: Option<String>,
    pub total_bytes: i64,
    pub config_bytes: i64,
    pub cache_bytes: i64,
    pub log_bytes: i64,
    pub confidence: f64,
    pub members: Vec<AppFileGroupMemberInsert>,
}

#[derive(Debug, Clone)]
pub struct AppFileGroupMemberInsert {
    pub file_id: String,
    pub role: String,
    pub confidence: f64,
    pub signals_json: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFileGroupRecord {
    pub id: String,
    pub installed_app_id: Option<String>,
    pub display_name: String,
    pub primary_path: Option<String>,
    pub total_bytes: i64,
    pub config_bytes: i64,
    pub cache_bytes: i64,
    pub log_bytes: i64,
    pub confidence: f64,
    pub members: Vec<AppFileGroupMemberRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFileGroupMemberRecord {
    pub file_id: String,
    pub path: String,
    pub role: String,
    pub confidence: f64,
    pub signals_json: String,
}

impl Database {
    pub fn insert_installed_app(&self, app: &InstalledAppInsert) -> Result<String, DbError> {
        let id = Uuid::new_v4().to_string();
        self.connection().execute(
            "INSERT INTO installed_apps (
                id, source, name, publisher, version, install_location, uninstall_command,
                estimated_size_bytes, app_type, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                app.source,
                app.name,
                app.publisher,
                app.version,
                app.install_location,
                app.uninstall_command,
                app.estimated_size_bytes,
                app.app_type,
                crate::utc_now()
            ],
        )?;
        Ok(id)
    }

    pub fn replace_installed_apps(&self, apps: &[InstalledAppInsert]) -> Result<(), DbError> {
        let tx = self.connection().unchecked_transaction()?;
        tx.execute("DELETE FROM installed_apps", [])?;
        let updated_at = crate::utc_now();
        for app in apps {
            tx.execute(
                "INSERT INTO installed_apps (
                    id, source, name, publisher, version, install_location, uninstall_command,
                    estimated_size_bytes, app_type, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    Uuid::new_v4().to_string(),
                    app.source,
                    app.name,
                    app.publisher,
                    app.version,
                    app.install_location,
                    app.uninstall_command,
                    app.estimated_size_bytes,
                    app.app_type,
                    updated_at
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_installed_apps(&self) -> Result<Vec<InstalledAppRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, source, name, publisher, version, install_location, uninstall_command,
                    estimated_size_bytes, app_type
             FROM installed_apps
             ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(InstalledAppRecord {
                id: row.get(0)?,
                source: row.get(1)?,
                name: row.get(2)?,
                publisher: row.get(3)?,
                version: row.get(4)?,
                install_location: row.get(5)?,
                uninstall_command: row.get(6)?,
                estimated_size_bytes: row.get(7)?,
                app_type: row.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn installed_app(&self, id: &str) -> Result<Option<InstalledAppRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, source, name, publisher, version, install_location, uninstall_command,
                    estimated_size_bytes, app_type
             FROM installed_apps
             WHERE id = ?1",
        )?;
        let record = stmt
            .query_row(params![id], |row| {
                Ok(InstalledAppRecord {
                    id: row.get(0)?,
                    source: row.get(1)?,
                    name: row.get(2)?,
                    publisher: row.get(3)?,
                    version: row.get(4)?,
                    install_location: row.get(5)?,
                    uninstall_command: row.get(6)?,
                    estimated_size_bytes: row.get(7)?,
                    app_type: row.get(8)?,
                })
            })
            .optional()?;
        Ok(record)
    }

    pub fn list_session_group_files(
        &self,
        session_id: &str,
    ) -> Result<Vec<SessionGroupFile>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT m.id, d.path, m.name, d.size_bytes, m.volume_serial, m.file_index, m.publisher
             FROM detected_files d
             JOIN file_metadata m ON m.path = d.path
             WHERE d.session_id = ?1
               AND d.skip_reason IS NULL
               AND m.file_type = 'file'
             ORDER BY d.path ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(SessionGroupFile {
                metadata_id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
                size_bytes: row.get(3)?,
                volume_serial: row.get(4)?,
                file_index: row.get(5)?,
                publisher: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn replace_app_file_groups(&self, groups: &[AppFileGroupInsert]) -> Result<(), DbError> {
        let tx = self.connection().unchecked_transaction()?;
        tx.execute("DELETE FROM app_file_group_members", [])?;
        tx.execute("DELETE FROM app_file_groups", [])?;
        for group in groups {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO app_file_groups (
                    id, installed_app_id, display_name, primary_path, total_bytes,
                    config_bytes, cache_bytes, log_bytes, confidence, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    group.installed_app_id,
                    group.display_name,
                    group.primary_path,
                    group.total_bytes,
                    group.config_bytes,
                    group.cache_bytes,
                    group.log_bytes,
                    group.confidence,
                    crate::utc_now()
                ],
            )?;
            for member in &group.members {
                tx.execute(
                    "INSERT INTO app_file_group_members (group_id, file_id, role, confidence, signals_json)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        id,
                        member.file_id,
                        member.role,
                        member.confidence,
                        member.signals_json
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_app_file_groups(&self) -> Result<Vec<AppFileGroupRecord>, DbError> {
        let mut stmt = self.connection().prepare(
            "SELECT id, installed_app_id, display_name, primary_path, total_bytes,
                    config_bytes, cache_bytes, log_bytes, confidence
             FROM app_file_groups
             ORDER BY display_name ASC",
        )?;
        let groups = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, f64>(8)?,
            ))
        })?;
        let mut out = Vec::new();
        for group in groups {
            let (
                id,
                installed_app_id,
                display_name,
                primary_path,
                total_bytes,
                config_bytes,
                cache_bytes,
                log_bytes,
                confidence,
            ) = group?;
            let mut member_stmt = self.connection().prepare(
                "SELECT m.file_id, f.path, m.role, m.confidence, m.signals_json
                 FROM app_file_group_members m
                 JOIN file_metadata f ON f.id = m.file_id
                 WHERE m.group_id = ?1
                 ORDER BY f.path ASC",
            )?;
            let members = member_stmt
                .query_map(params![id], |row| {
                    Ok(AppFileGroupMemberRecord {
                        file_id: row.get(0)?,
                        path: row.get(1)?,
                        role: row.get(2)?,
                        confidence: row.get(3)?,
                        signals_json: row.get(4)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(AppFileGroupRecord {
                id,
                installed_app_id,
                display_name,
                primary_path,
                total_bytes,
                config_bytes,
                cache_bytes,
                log_bytes,
                confidence,
                members,
            });
        }
        Ok(out)
    }

    pub fn get_scan_result(
        &self,
        session_id: &str,
        metric: &str,
    ) -> Result<Option<String>, DbError> {
        let value = self
            .connection()
            .query_row(
                "SELECT value_json FROM scan_results WHERE session_id = ?1 AND metric = ?2",
                params![session_id, metric],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }
}
