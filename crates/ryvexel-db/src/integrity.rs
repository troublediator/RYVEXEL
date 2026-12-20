use rusqlite::Connection;

use crate::error::DbError;

pub fn check_integrity(conn: &Connection) -> Result<(), DbError> {
    let result: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| DbError::Integrity(e.to_string()))?;
    if result != "ok" {
        return Err(DbError::Integrity(result));
    }

    let mut stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|e| DbError::Integrity(e.to_string()))?;
    let mut rows = stmt
        .query([])
        .map_err(|e| DbError::Integrity(e.to_string()))?;
    if rows
        .next()
        .map_err(|e| DbError::Integrity(e.to_string()))?
        .is_some()
    {
        return Err(DbError::Integrity(
            "foreign_key_check reported at least one violation".into(),
        ));
    }
    Ok(())
}

pub fn foreign_keys_enabled(conn: &Connection) -> Result<bool, DbError> {
    let enabled: i64 = conn
        .pragma_query_value(None, "foreign_keys", |row| row.get(0))
        .map_err(DbError::from)?;
    Ok(enabled == 1)
}
