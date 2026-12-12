//! Schema migration helpers.

use anyhow::Result;
use rusqlite::Connection;

/// The embedded schema, compiled into the binary.
pub const SCHEMA: &str = include_str!("../../schema.sql");

/// Create the schema when the database is empty.
pub fn apply(conn: &Connection) -> Result<()> {
    let tables: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'targets'",
        [],
        |row| row.get(0),
    )?;
    if tables == 0 {
        conn.execute_batch(SCHEMA)?;
        set_version(conn, 1)?;
    }
    Ok(())
}

/// Read the schema version from `PRAGMA user_version`.
pub fn schema_version(conn: &Connection) -> Result<i64> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(version)
}

/// Store the schema version in `PRAGMA user_version`.
pub fn set_version(conn: &Connection, version: i64) -> Result<()> {
    conn.execute_batch(&format!("PRAGMA user_version = {version};"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_only_once() {
        let conn = Connection::open_in_memory().expect("memory db");
        apply(&conn).expect("first apply");
        apply(&conn).expect("second apply is a no-op");
        assert_eq!(schema_version(&conn).expect("version"), 1);
    }
}
