//! Target queries.

use crate::error::RlError;
use crate::model::{Target, TargetSummary};
use crate::store::{Store, Upsert};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_target(row: &rusqlite::Row<'_>) -> rusqlite::Result<Target> {
    Ok(Target {
        id: row.get(0)?,
        name: row.get(1)?,
        scope: row.get(2)?,
        notes: row.get(3)?,
        created_at: row.get(4)?,
    })
}

impl Store {
    /// Insert a target and return its row id. Fails when the name exists.
    pub fn insert_target(&self, name: &str, scope: &str, notes: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO targets (name, scope, notes) VALUES (?1, ?2, ?3)",
            params![name, scope, notes],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Insert a target, or update scope and notes when the name exists.
    pub fn upsert_target(&self, name: &str, scope: &str, notes: &str) -> Result<(i64, Upsert)> {
        match self.target_by_name(name)? {
            Some(existing) => {
                self.conn.execute(
                    "UPDATE targets SET scope = ?1, notes = ?2 WHERE id = ?3",
                    params![scope, notes, existing.id],
                )?;
                Ok((existing.id, Upsert::Updated))
            }
            None => Ok((self.insert_target(name, scope, notes)?, Upsert::Inserted)),
        }
    }

    /// Fetch a target by row id.
    pub fn get_target(&self, id: i64) -> Result<Option<Target>> {
        let target = self
            .conn
            .query_row(
                "SELECT id, name, scope, notes, created_at FROM targets WHERE id = ?1",
                params![id],
                map_target,
            )
            .optional()?;
        Ok(target)
    }

    /// Fetch a target by name.
    pub fn target_by_name(&self, name: &str) -> Result<Option<Target>> {
        let target = self
            .conn
            .query_row(
                "SELECT id, name, scope, notes, created_at FROM targets WHERE name = ?1",
                params![name],
                map_target,
            )
            .optional()?;
        Ok(target)
    }

    /// Resolve a target name to its row id.
    pub fn target_id(&self, name: &str) -> Result<i64> {
        let target = self
            .conn
            .query_row(
                "SELECT id FROM targets WHERE name = ?1",
                params![name],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        target.ok_or_else(|| RlError::TargetNotFound(name.to_string()).into())
    }

    /// List every target, ordered by name.
    pub fn list_targets(&self) -> Result<Vec<Target>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, scope, notes, created_at FROM targets ORDER BY name")?;
        let rows = stmt.query_map([], map_target)?;
        let mut targets = Vec::new();
        for row in rows {
            targets.push(row?);
        }
        Ok(targets)
    }

    /// Delete a target by name. Returns the number of deleted rows.
    pub fn delete_target(&self, name: &str) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM targets WHERE name = ?1", params![name])?;
        Ok(changed)
    }

    /// Per-target counts for the overview tab and `target show`.
    pub fn target_summaries(&self) -> Result<Vec<TargetSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name, t.scope,
                (SELECT COUNT(*) FROM subdomains s WHERE s.target_id = t.id),
                (SELECT COUNT(*) FROM endpoints e WHERE e.target_id = t.id),
                (SELECT COUNT(*) FROM findings f WHERE f.target_id = t.id)
             FROM targets t ORDER BY t.name",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TargetSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                scope: row.get(2)?,
                subdomains: row.get(3)?,
                endpoints: row.get(4)?,
                findings: row.get(5)?,
            })
        })?;
        let mut summaries = Vec::new();
        for row in rows {
            summaries.push(row?);
        }
        Ok(summaries)
    }

    /// Subdomain, endpoint and finding counts for one target.
    pub fn counts(&self, target_id: i64) -> Result<(i64, i64, i64)> {
        let subdomains: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM subdomains WHERE target_id = ?1",
            params![target_id],
            |row| row.get(0),
        )?;
        let endpoints: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM endpoints WHERE target_id = ?1",
            params![target_id],
            |row| row.get(0),
        )?;
        let findings: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM findings WHERE target_id = ?1",
            params![target_id],
            |row| row.get(0),
        )?;
        Ok((subdomains, endpoints, findings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_list_and_delete() {
        let store = Store::open_in_memory().expect("store");
        let id = store
            .insert_target("acme", "*.acme.test", "")
            .expect("insert");
        assert!(id > 0);
        let targets = store.list_targets().expect("list");
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].name, "acme");
        assert_eq!(store.delete_target("acme").expect("delete"), 1);
        assert!(store.list_targets().expect("list").is_empty());
    }

    #[test]
    fn upsert_reports_insert_or_update() {
        let store = Store::open_in_memory().expect("store");
        let (_, first) = store.upsert_target("acme", "one", "").expect("upsert");
        assert_eq!(first, Upsert::Inserted);
        let (_, second) = store.upsert_target("acme", "two", "").expect("upsert");
        assert_eq!(second, Upsert::Updated);
        let target = store.target_by_name("acme").expect("query").expect("found");
        assert_eq!(target.scope, "two");
    }

    #[test]
    fn missing_target_is_an_error() {
        let store = Store::open_in_memory().expect("store");
        assert!(store.target_id("nope").is_err());
        assert!(store.get_target(42).expect("query").is_none());
    }

    #[test]
    fn summaries_count_children() {
        let store = Store::open_in_memory().expect("store");
        let id = store.insert_target("acme", "", "").expect("target");
        store
            .upsert_subdomain(id, "www.acme.test", "test", true, &[])
            .expect("subdomain");
        let summaries = store.target_summaries().expect("summaries");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].subdomains, 1);
        assert_eq!(store.counts(id).expect("counts"), (1, 0, 0));
    }
}
