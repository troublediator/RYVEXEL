use rusqlite::Connection;

use crate::error::DbError;

pub fn check_integrity(conn: &Connection) -> Result<(), DbError> {
    let result: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(integrity_error)?;
    if result != "ok" {
        return Err(DbError::Integrity(result));
    }

    let mut stmt = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(integrity_error)?;
    let mut rows = stmt
        .query([])
        .map_err(integrity_error)?;
    if rows
        .next()
        .map_err(integrity_error)?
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

fn integrity_error(err: rusqlite::Error) -> DbError {
    if crate::sqlite_is_transient(&err) {
        DbError::Sqlite(err)
    } else {
        DbError::Integrity(err.to_string())
    }
}
