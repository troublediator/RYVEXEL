use rusqlite::Connection;

use crate::error::DbError;

pub const SCHEMA_VERSION: i32 = 1;

const MIGRATION_001: &str = include_str!("../migrations/001_init.sql");

pub fn apply_migrations(conn: &Connection) -> Result<i32, DbError> {
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| DbError::Migration(e.to_string()))?;

    let current: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| DbError::Migration(e.to_string()))?;

    if current > SCHEMA_VERSION {
        return Err(DbError::Migration(format!(
            "database user_version {current} is newer than supported {SCHEMA_VERSION}"
        )));
    }

    if current < 1 {
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| DbError::Migration(e.to_string()))?;
        tx.execute_batch(MIGRATION_001)
            .map_err(|e| DbError::Migration(e.to_string()))?;
        tx.pragma_update(None, "user_version", 1)
            .map_err(|e| DbError::Migration(e.to_string()))?;
        tx.commit()
            .map_err(|e| DbError::Migration(e.to_string()))?;
    }

    let applied: i32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| DbError::Migration(e.to_string()))?;
    Ok(applied)
}
