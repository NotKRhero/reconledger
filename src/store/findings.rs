//! Finding queries.

use crate::model::Finding;
use crate::store::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_finding(row: &rusqlite::Row<'_>) -> rusqlite::Result<Finding> {
    Ok(Finding {
        id: row.get(0)?,
        target_id: row.get(1)?,
        title: row.get(2)?,
        severity: row.get(3)?,
        cvss: row.get(4)?,
        status: row.get(5)?,
        body_md: row.get(6)?,
        created_at: row.get(7)?,
    })
}

impl Store {
    /// Insert a finding and return its row id.
    pub fn insert_finding(
        &self,
        target_id: i64,
        title: &str,
        severity: &str,
        cvss: Option<f64>,
        status: &str,
        body_md: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO findings (target_id, title, severity, cvss, status, body_md)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![target_id, title, severity, cvss, status, body_md],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Fetch one finding by id.
    pub fn get_finding(&self, id: i64) -> Result<Option<Finding>> {
        let finding = self
            .conn
            .query_row(
                "SELECT id, target_id, title, severity, cvss, status, body_md, created_at
                 FROM findings WHERE id = ?1",
                params![id],
                map_finding,
            )
            .optional()?;
        Ok(finding)
    }

    /// List findings of a target, newest first.
    pub fn list_findings_by_target(&self, target_id: i64) -> Result<Vec<Finding>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, title, severity, cvss, status, body_md, created_at
             FROM findings WHERE target_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![target_id], map_finding)?;
        let mut findings = Vec::new();
        for row in rows {
            findings.push(row?);
        }
        Ok(findings)
    }

    /// Change the workflow status of a finding.
    pub fn update_finding_status(&self, id: i64, status: &str) -> Result<usize> {
        let changed = self.conn.execute(
            "UPDATE findings SET status = ?1 WHERE id = ?2",
            params![status, id],
        )?;
        Ok(changed)
    }

    /// Delete a finding. Returns the number of deleted rows.
    pub fn delete_finding(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM findings WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_list_and_update() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let id = store
            .insert_finding(
                target,
                "Reflected XSS",
                "high",
                Some(7.4),
                "open",
                "payload reflected in q",
            )
            .expect("insert");
        let finding = store.get_finding(id).expect("get").expect("present");
        assert_eq!(finding.severity, "high");
        assert_eq!(finding.cvss, Some(7.4));
        assert_eq!(
            store.update_finding_status(id, "reported").expect("update"),
            1
        );
        assert_eq!(
            store.get_finding(id).expect("get").expect("present").status,
            "reported"
        );
        assert_eq!(
            store.list_findings_by_target(target).expect("list").len(),
            1
        );
        assert_eq!(store.delete_finding(id).expect("delete"), 1);
        assert!(store.get_finding(id).expect("get").is_none());
    }
}
