//! SQLite store: one connection, one method set per entity.

pub mod endpoints;
pub mod findings;
pub mod http_raw;
pub mod migrate;
pub mod notes;
pub mod params;
pub mod screenshots;
pub mod subdomains;
pub mod targets;

use anyhow::Result;
use rusqlite::Connection;
use std::path::Path;

/// An open SQLite database. The schema is applied on first open.
pub struct Store {
    pub(crate) conn: Connection,
}

/// Result of an insert-or-update operation, used for import statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upsert {
    /// The row did not exist and was created.
    Inserted,
    /// The row existed and was updated.
    Updated,
}

impl Store {
    /// Open a database file and apply the schema when it is empty.
    ///
    /// More than one process can read the same database, so a short busy
    /// timeout stops a second reader from failing at once.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        migrate::apply(&conn)?;
        Ok(Self { conn })
    }

    /// Open a private in-memory database, used by tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        migrate::apply(&conn)?;
        Ok(Self { conn })
    }

    /// Start a transaction for bulk work.
    pub fn transaction(&mut self) -> Result<rusqlite::Transaction<'_>> {
        Ok(self.conn.transaction()?)
    }

    /// Current UTC timestamp in SQLite's `datetime('now')` format.
    pub fn now(&self) -> Result<String> {
        let stamp: String = self
            .conn
            .query_row("SELECT datetime('now')", [], |row| row.get(0))?;
        Ok(stamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_is_applied_on_open() {
        let store = Store::open_in_memory().expect("store");
        assert!(store.list_targets().expect("list").is_empty());
    }

    #[test]
    fn transaction_rolls_back_on_drop() {
        let mut store = Store::open_in_memory().expect("store");
        {
            let tx = store.transaction().expect("tx");
            tx.execute("INSERT INTO targets (name) VALUES ('rolled-back')", [])
                .expect("insert");
        }
        assert!(store.list_targets().expect("list").is_empty());
    }
}
